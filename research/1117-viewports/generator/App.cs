using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;
using Autodesk.Revit.UI.Events;

namespace RvtViews1117
{
    /// <summary>
    /// Original generator for the rvt-rs issue #1117 viewport fixture.
    /// This is a Windows-only Revit 2019/2020 add-in. It creates a brand-new
    /// project with Application.NewProjectDocument(UnitSystem.Imperial), creates
    /// all fixture content programmatically, observes the placed viewports through
    /// the Revit API, and saves the model. It never opens third-party documents.
    /// </summary>
    public class App : IExternalApplication
    {
        private static readonly string Root = ResolveRoot();
        private static string ResolveRoot()
        {
            string configured = Environment.GetEnvironmentVariable("RVT_VIEWS_1117_ROOT");
            if (!string.IsNullOrEmpty(configured)) return Path.GetFullPath(configured);
            // Build output is out\<year>\ below the generator directory; the fixture root is
            // three levels above the add-in assembly, so no machine-specific path is required.
            string assemblyDir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            return Path.GetFullPath(Path.Combine(assemblyDir, "..", "..", ".."));
        }

        private static string RunDir = Path.Combine(Root, "run-2019");
        private static string LogPath = Path.Combine(RunDir, "generator.log");
        private static ControlledApplication _app;
        private static bool _started;
        private static UIApplication _uiApp;
        private static Application _fullApp;
        private static ElementId _level1;
        private static ElementId _level2;
        private static ElementId _floorPlanType;
        private static ElementId _sectionType;
        private static ElementId _elevationType;
        private static double _wallWidth;
        private static int _wallCount;
        private static int _floorCount;
        private static int _plinthCount;

        public Result OnStartup(UIControlledApplication application)
        {
            try
            {
                _app = application.ControlledApplication;
                RunDir = Path.Combine(Root, "run-" + _app.VersionNumber);
                LogPath = Path.Combine(RunDir, "generator.log");
                Directory.CreateDirectory(RunDir);
                File.WriteAllText(LogPath,
                    "STARTUP utc=" + DateTime.UtcNow.ToString("o") +
                    " assembly=" + Assembly.GetExecutingAssembly().Location + "\r\n");
                // UIControlledApplication keeps the real UIApplication in a private field in
                // the installed Revit 2019 API; that valid proxy exposes the full Application.
                FieldInfo uiField = typeof(UIControlledApplication).GetField(
                    "m_uiapplication", BindingFlags.Instance | BindingFlags.NonPublic);
                if (uiField == null) throw new MissingFieldException("UIControlledApplication.m_uiapplication");
                _uiApp = (UIApplication)uiField.GetValue(application);
                if (_uiApp == null) throw new InvalidOperationException("m_uiapplication was null");
                _fullApp = _uiApp.Application;
                application.Idling += OnIdling;
                Log("SUBSCRIBED Idling");
            }
            catch (Exception ex)
            {
                try
                {
                    Directory.CreateDirectory(Root);
                    File.AppendAllText(Path.Combine(Root, "startup-error.log"),
                        DateTime.UtcNow.ToString("o") + " version=" + (_app == null ? "<null>" : _app.VersionNumber) + "\r\n" + ex.ToString() + "\r\n");
                }
                catch { }
                return Result.Failed;
            }
            return Result.Succeeded;
        }

        public Result OnShutdown(UIControlledApplication application)
        {
            Log("SHUTDOWN");
            return Result.Succeeded;
        }

        private static void Log(string s)
        {
            try
            {
                Directory.CreateDirectory(RunDir);
                File.AppendAllText(LogPath, DateTime.UtcNow.ToString("o") + " " + s + "\r\n", Encoding.UTF8);
            }
            catch { }
        }

        private static void OnIdling(object sender, IdlingEventArgs args)
        {
            if (_started) return;
            _started = true;
            string donePath = Path.Combine(RunDir, "done.txt");
            try
            {
                Run();
                File.WriteAllText(donePath, "SUCCESS " + DateTime.UtcNow.ToString("o") + "\r\n");
                Log("DONE_SUCCESS");
            }
            catch (Exception ex)
            {
                Log("FATAL " + ex);
                try { File.WriteAllText(donePath, "FAILED " + ex.ToString() + "\r\n"); } catch { }
            }
        }

        private class WarningLogger : IFailuresPreprocessor
        {
            public FailureProcessingResult PreprocessFailures(FailuresAccessor accessor)
            {
                foreach (FailureMessageAccessor message in accessor.GetFailureMessages())
                {
                    try
                    {
                        File.AppendAllText(Path.Combine(RunDir, "warnings.log"),
                            message.GetSeverity().ToString() + " | " + message.GetDescriptionText() + "\r\n");
                    }
                    catch { }
                    if (message.GetSeverity() == FailureSeverity.Warning)
                        accessor.DeleteWarning(message);
                }
                return FailureProcessingResult.Continue;
            }
        }

        private static void InTx(Document doc, string name, Action body)
        {
            using (Transaction tx = new Transaction(doc, name))
            {
                tx.Start();
                FailureHandlingOptions failureOptions = tx.GetFailureHandlingOptions();
                failureOptions.SetFailuresPreprocessor(new WarningLogger());
                tx.SetFailureHandlingOptions(failureOptions);
                try
                {
                    body();
                    Log("COMMIT " + name + " status=" + tx.Commit().ToString());
                }
                catch
                {
                    if (tx.HasStarted()) tx.RollBack();
                    throw;
                }
            }
        }

        private static string F(double value)
        {
            return value.ToString("0.####", CultureInfo.InvariantCulture);
        }

        private static string P(string label, XYZ p)
        {
            return label + "=(" + F(p.X) + "," + F(p.Y) + "," + F(p.Z) + ")";
        }

        private static List<object> V3(XYZ p)
        {
            return new List<object> { p.X, p.Y, p.Z };
        }

        private static Dictionary<string, object> Box3(BoundingBoxXYZ b)
        {
            return new Dictionary<string, object>
            {
                { "Min", V3(b.Min) },
                { "Max", V3(b.Max) }
            };
        }

        private static Dictionary<string, object> ViewOutlineInfo(BoundingBoxUV o)
        {
            return new Dictionary<string, object>
            {
                { "Min", new List<object> { o.Min.U, o.Min.V } },
                { "Max", new List<object> { o.Max.U, o.Max.V } }
            };
        }

        private static List<int> TitleBlockIds(Document doc, ViewSheet sheet)
        {
            return new FilteredElementCollector(doc, sheet.Id)
                .OfCategory(BuiltInCategory.OST_TitleBlocks)
                .WhereElementIsNotElementType()
                .Select(e => e.Id.IntegerValue)
                .ToList();
        }

        private static Dictionary<string, object> TransformInfo(Transform t)
        {
            return new Dictionary<string, object>
            {
                { "Origin", V3(t.Origin) },
                { "BasisX", V3(t.BasisX) },
                { "BasisY", V3(t.BasisY) },
                { "BasisZ", V3(t.BasisZ) }
            };
        }

        private static void Run()
        {
            Stopwatch sw = Stopwatch.StartNew();
            Document doc = null;
            try
            {
                Log("NEW_PROJECT_BEGIN revit=" + _fullApp.VersionNumber + " build=" + _fullApp.VersionBuild);
                // Deliberately no template path: this is the built-in no-template constructor.
                doc = _fullApp.NewProjectDocument(UnitSystem.Imperial);
                if (doc == null) throw new Exception("NewProjectDocument(UnitSystem.Imperial) returned null");
                Log("NEW_PROJECT_OK title=" + doc.Title + " path=" + doc.PathName +
                    " type=" + doc.GetType().FullName + " units=" + doc.DisplayUnitSystem);

                BuildSyntheticModel(doc);
                Log("MODEL_OK walls=" + _wallCount + " floors=" + _floorCount + " plinth=" + _plinthCount +
                    " levels=" + _level1.IntegerValue + "," + _level2.IntegerValue);

                // An unplaced host for elevation markers. It has no active crop.
                ViewPlan hostPlan = MakePlan(doc, "1117 Host Plan - unplaced", 100, false, null);

                var defs = new List<ViewportDef>();
                var cases = new List<CaseDef>();

                // Case A: plans with active crop regions deliberately centered away from project origin.
                cases.Add(new CaseDef { Id = "A", Name = "plan crop on, crop region off-origin, two scales" });
                defs.Add(new ViewportDef
                {
                    Label = "A1 Plan crop 1-100",
                    CaseId = "A", Col = 0, Row = 0,
                    // Generous rectangle: a cropped plan's Outline is the union of its crop
                    // boundary and visible annotations (elevation markers included). Keeping
                    // all of those graphics inside the crop makes the two centre definitions
                    // agree for the baseline A rows, isolating the other cases.
                    View = MakePlan(doc, "1117 A1 Plan crop 1-100", 100, true, new Rect(-30, -25, 100, 50))
                });
                defs.Add(new ViewportDef
                {
                    Label = "A2 Plan crop 1-50",
                    CaseId = "A", Col = 1, Row = 0,
                    View = MakePlan(doc, "1117 A2 Plan crop 1-50", 50, true, new Rect(-40, -30, 110, 55))
                });
                defs.Add(new ViewportDef
                {
                    Label = "A3 Plan crop 1-100",
                    CaseId = "A", Col = 2, Row = 0,
                    View = MakePlan(doc, "1117 A3 Plan crop 1-100", 100, true, new Rect(-30, -25, 105, 48))
                });

                // Case B: one real section view and two real elevation views.
                cases.Add(new CaseDef { Id = "B", Name = "section and elevations, crop on" });
                defs.Add(new ViewportDef
                {
                    Label = "B1 Section 1-100",
                    CaseId = "B", Col = 0, Row = 1,
                    View = MakeSection(doc)
                });
                defs.Add(new ViewportDef
                {
                    Label = "B2 South-facing Elevation East Side 1-100",
                    CaseId = "B", Col = 1, Row = 1,
                    View = MakeElevation(doc, "1117 B2 South-facing Elevation East Side 1-100",
                        new XYZ(86, 32, 0), new XYZ(28, 12, 0), hostPlan)
                });
                defs.Add(new ViewportDef
                {
                    Label = "B3 South-facing Elevation North Side 1-100",
                    CaseId = "B", Col = 2, Row = 1,
                    View = MakeElevation(doc, "1117 B3 South-facing Elevation North Side 1-100",
                        new XYZ(20, 32, 0), new XYZ(28, 12, 0), hostPlan)
                });

                // Case C: plans with the crop region switched off.
                cases.Add(new CaseDef { Id = "C", Name = "plans, crop region off" });
                defs.Add(new ViewportDef
                {
                    Label = "C1 Plan crop OFF 1-100",
                    CaseId = "C", Col = 0, Row = 2,
                    View = MakePlan(doc, "1117 C1 Plan crop OFF 1-100", 100, false, new Rect(-32, -16, 74, 42))
                });
                defs.Add(new ViewportDef
                {
                    Label = "C2 Plan crop OFF 1-50",
                    CaseId = "C", Col = 1, Row = 2,
                    View = MakePlan(doc, "1117 C2 Plan crop OFF 1-50", 50, false, new Rect(-30, -14, 72, 40))
                });
                defs.Add(new ViewportDef
                {
                    Label = "C3 Plan crop OFF 1-75",
                    CaseId = "C", Col = 2, Row = 2,
                    View = MakePlan(doc, "1117 C3 Plan crop OFF 1-75", 75, false, new Rect(-34, -18, 76, 44))
                });

                // Case D: active off-origin crop; placed then turned in both supported directions.
                cases.Add(new CaseDef { Id = "D", Name = "plans turned on the sheet, clockwise and counterclockwise" });
                defs.Add(new ViewportDef
                {
                    Label = "D1 Plan turned Clockwise",
                    CaseId = "D", Col = 0, Row = 3, Rotation = ViewportRotation.Clockwise,
                    View = MakePlan(doc, "1117 D1 Plan turned Clockwise", 100, true, new Rect(-28, -18, 68, 38))
                });
                defs.Add(new ViewportDef
                {
                    Label = "D2 Plan turned Counterclockwise",
                    CaseId = "D", Col = 1, Row = 3, Rotation = ViewportRotation.Counterclockwise,
                    View = MakePlan(doc, "1117 D2 Plan turned Counterclockwise", 100, true, new Rect(-30, -16, 70, 40))
                });

                // Case E: annotation crop active, with a different wide side on each plan.
                cases.Add(new CaseDef { Id = "E", Name = "plans, annotation crop on with one wide side" });
                ViewPlan e1 = MakePlan(doc, "1117 E1 Plan annotation crop LEFT wide", 100, true, new Rect(-20, -10, 50, 30));
                ViewPlan e2 = MakePlan(doc, "1117 E2 Plan annotation crop RIGHT wide", 100, true, new Rect(-10, -10, 55, 30));
                ViewPlan e3 = MakePlan(doc, "1117 E3 Plan annotation crop TOP wide", 100, true, new Rect(-15, -5, 50, 25));
                ConfigureAnnotationCrop(doc, e1, "LEFT", new AnnotationOffsets { Left = 0.25, Right = 0.04, Top = 0.04, Bottom = 0.04 }, new XYZ(-33, 10, 0), "1117 annotation in LEFT margin");
                ConfigureAnnotationCrop(doc, e2, "RIGHT", new AnnotationOffsets { Left = 0.04, Right = 0.35, Top = 0.04, Bottom = 0.04 }, new XYZ(65, 10, 0), "1117 annotation in RIGHT margin");
                ConfigureAnnotationCrop(doc, e3, "TOP", new AnnotationOffsets { Left = 0.04, Right = 0.04, Top = 0.30, Bottom = 0.04 }, new XYZ(8, 36, 0), "1117 annotation in TOP margin");
                defs.Add(new ViewportDef { Label = "E1 Plan annotation crop LEFT wide", CaseId = "E", Col = 0, Row = 4, View = e1 });
                defs.Add(new ViewportDef { Label = "E2 Plan annotation crop RIGHT wide", CaseId = "E", Col = 1, Row = 4, View = e2 });
                defs.Add(new ViewportDef { Label = "E3 Plan annotation crop TOP wide", CaseId = "E", Col = 2, Row = 4, View = e3 });

                // One original placeholder-less sheet, with no title block (InvalidElementId).
                ViewSheet sheet = null;
                InTx(doc, "1117: create original empty sheet (no title block)", delegate
                {
                    sheet = ViewSheet.Create(doc, ElementId.InvalidElementId);
                    sheet.SheetNumber = "1117-S1";
                    sheet.Name = "1117 Viewport Observation Sheet";
                });
                Log("SHEET_OK id=" + sheet.Id.IntegerValue + " number=" + sheet.SheetNumber + " name=" + sheet.Name +
                    " titleBlockIds=[" + string.Join(",", TitleBlockIds(doc, sheet)) + "]");

                // Place each view, set its sheet point, and turn where requested.
                PlaceViewports(doc, sheet, defs);

                // Labels are fixture documentation only; they are not part of the API truth fields.
                AddSheetLabels(doc, sheet, cases);

                // Build the API truth while the document is live.
                Log("OBSERVE_BEGIN");
                Dictionary<string, object> truth = BuildTruth(doc, sheet, defs, cases);
                string truthPath = Path.Combine(RunDir, "api-truth.json");
                File.WriteAllText(truthPath, Json.Serialize(truth), new UTF8Encoding(false));
                Log("TRUTH_WRITTEN " + truthPath);

                // Save an owned, compact model. No backup siblings.
                if (File.Exists(Path.Combine(Root, "model.rvt")))
                    File.Delete(Path.Combine(Root, "model.rvt"));
                SaveAsOptions so = new SaveAsOptions
                {
                    OverwriteExistingFile = true,
                    Compact = true
                };
                try { so.MaximumBackups = 0; } catch { }
                doc.SaveAs(Path.Combine(Root, "model.rvt"), so);
                Log("SAVE_OK path=" + doc.PathName + " title=" + doc.Title + " elapsed_ms=" + sw.ElapsedMilliseconds);
            }
            finally
            {
                if (doc != null)
                {
                    try { doc.Close(false); Log("DOC_CLOSED"); }
                    catch (Exception ex) { Log("CLOSE_WARN " + ex.Message); }
                }
            }
        }

        private static void BuildSyntheticModel(Document doc)
        {
            var wallTypes = new FilteredElementCollector(doc).OfClass(typeof(WallType)).Cast<WallType>().ToList();
            var floorTypes = new FilteredElementCollector(doc).OfClass(typeof(FloorType)).Cast<FloorType>().ToList();
            foreach (WallType t in wallTypes)
            {
                try { Log("BASE_WALL_TYPE id=" + t.Id.IntegerValue + " name=" + t.Name + " kind=" + t.Kind + " width=" + t.Width); }
                catch { Log("BASE_WALL_TYPE id=" + t.Id.IntegerValue + " name=" + t.Name); }
            }
            foreach (FloorType t in floorTypes)
            {
                try { Log("BASE_FLOOR_TYPE id=" + t.Id.IntegerValue + " name=" + t.Name + " foundation=" + t.IsFoundationSlab); }
                catch { Log("BASE_FLOOR_TYPE id=" + t.Id.IntegerValue + " name=" + t.Name); }
            }

            WallType customWall = null;
            FloorType customFloor = null;

            InTx(doc, "1117: original project metadata, levels, types and masonry geometry", delegate
            {
                ProjectInfo pi = doc.ProjectInformation;
                pi.Author = "WallanceLee";
                pi.Number = "1117";
                pi.Name = "Synthetic Viewport Observation Study";
                pi.BuildingName = "1117 Synthetic Massing";
                pi.ClientName = "Public synthetic fixture";
                pi.Address = "Original test model; no real site";
                pi.OrganizationName = "Public rvt-rs research fixture";
                pi.OrganizationDescription = "Generated from scratch for rvt-rs issue 1117; not a real project.";
                pi.Status = "Synthetic";
                pi.IssueDate = "2026-12-24";

                Level l1 = Level.Create(doc, 0.0);
                l1.Name = "1117 L1 - Exhibit Floor";
                _level1 = l1.Id;
                Level l2 = Level.Create(doc, 12.0);
                l2.Name = "1117 L2 - Overlook Datum";
                _level2 = l2.Id;

                WallType baseWall = wallTypes.FirstOrDefault(t => { try { return t.Kind == WallKind.Basic; } catch { return false; } })
                                   ?? wallTypes.First();
                customWall = baseWall.Duplicate("1117 Synthetic Masonry Wall") as WallType;
                if (customWall == null) throw new Exception("Could not duplicate a custom wall type");
                _wallWidth = customWall.Width;
                Log("CUSTOM_WALL_TYPE id=" + customWall.Id.IntegerValue + " name=" + customWall.Name +
                    " kind=" + customWall.Kind + " width=" + customWall.Width);

                FloorType baseFloor = floorTypes.FirstOrDefault(t => { try { return !t.IsFoundationSlab; } catch { return false; } })
                                      ?? floorTypes.First();
                customFloor = baseFloor.Duplicate("1117 Synthetic Floor Slab") as FloorType;
                Log("CUSTOM_FLOOR_TYPE id=" + (customFloor == null ? -1 : customFloor.Id.IntegerValue) +
                    " name=" + (customFloor == null ? "<none>" : customFloor.Name));

                var viewTypes = new FilteredElementCollector(doc).OfClass(typeof(ViewFamilyType)).Cast<ViewFamilyType>().ToList();
                foreach (ViewFamilyType vt in viewTypes)
                    Log("VIEW_FAMILY_TYPE id=" + vt.Id.IntegerValue + " name=" + vt.Name + " family=" + vt.ViewFamily);
                _floorPlanType = viewTypes.First(v => v.ViewFamily == ViewFamily.FloorPlan).Id;
                _sectionType = viewTypes.First(v => v.ViewFamily == ViewFamily.Section).Id;
                _elevationType = viewTypes.First(v => v.ViewFamily == ViewFamily.Elevation).Id;

                // All dimensions below are Revit internal feet. The coordinates are invented.
                AddWallLoop(doc, customWall, l1, "Main Hall", 0, 0, 40, 24, 12);
                AddWallLoop(doc, customWall, l1, "Connector Gallery", 40, 8, 52, 16, 8);
                AddWallLoop(doc, customWall, l1, "East Wing", 52, -4, 68, 20, 16);
                AddWallLoop(doc, customWall, l1, "West Annex", -20, 4, -8, 18, 9);
                Wall.Create(doc, Line.CreateBound(new XYZ(14, 12, 0), new XYZ(26, 12, 0)),
                    customWall.Id, l1.Id, 4.0, 0.0, false, false);
                _wallCount++;
            });

            if (customFloor != null)
            {
                try
                {
                    InTx(doc, "1117: original floor slabs", delegate
                    {
                        AddRectangleFloor(doc, customFloor, _level1, 0, 0, 40, 24);
                        AddRectangleFloor(doc, customFloor, _level1, 40, 8, 52, 16);
                        AddRectangleFloor(doc, customFloor, _level1, 52, -4, 68, 20);
                        AddRectangleFloor(doc, customFloor, _level1, -20, 4, -8, 18);
                    });
                    Log("FLOORS_OK count=" + _floorCount);
                }
                catch (Exception ex)
                {
                    Log("FLOOR_API_FALLBACK " + ex.Message);
                    _floorCount = 0;
                    try
                    {
                        InTx(doc, "1117: original floor slabs as direct shapes", delegate
                        {
                            AddDirectShapeBox(doc, "1117 Slab - Main Hall", "1117 Floor Slab DirectShape", BuiltInCategory.OST_Floors, 0, 0, 40, 24, 0, 0.35);
                            AddDirectShapeBox(doc, "1117 Slab - Connector Gallery", "1117 Floor Slab DirectShape", BuiltInCategory.OST_Floors, 40, 8, 52, 16, 0, 0.35);
                            AddDirectShapeBox(doc, "1117 Slab - East Wing", "1117 Floor Slab DirectShape", BuiltInCategory.OST_Floors, 52, -4, 68, 20, 0, 0.35);
                            AddDirectShapeBox(doc, "1117 Slab - West Annex", "1117 Floor Slab DirectShape", BuiltInCategory.OST_Floors, -20, 4, -8, 18, 0, 0.35);
                        });
                        Log("FLOORS_DIRECT_SHAPE_OK count=" + _floorCount);
                    }
                    catch (Exception ex2) { Log("FLOORS_DIRECT_SHAPE_FAILED " + ex2.Message); }
                }
            }

            // A small annotation-free free-standing plinth gives plans and elevations a third distinct volume.
            try
            {
                InTx(doc, "1117: original courtyard plinth direct shape", delegate
                {
                    AddDirectShapeBox(doc, "1117 Courtyard Plinth", "1117 Courtyard Plinth", BuiltInCategory.OST_GenericModel, 2, -13, 12, -7, 0, 1.5);
                });
                Log("PLINTH_OK count=" + _plinthCount);
            }
            catch (Exception ex) { Log("PLINTH_SKIPPED " + ex.Message); }
        }

        private static void AddWallLoop(Document doc, WallType wallType, Level level, string label,
            double x0, double y0, double x1, double y1, double height)
        {
            XYZ a = new XYZ(x0, y0, 0), b = new XYZ(x1, y0, 0), c = new XYZ(x1, y1, 0), d = new XYZ(x0, y1, 0);
            AddWall(doc, wallType, level, a, b, height);
            AddWall(doc, wallType, level, b, c, height);
            AddWall(doc, wallType, level, c, d, height);
            AddWall(doc, wallType, level, d, a, height);
            Log("WALL_LOOP " + label + " height=" + F(height));
        }

        private static void AddWall(Document doc, WallType wallType, Level level, XYZ a, XYZ b, double height)
        {
            Wall w = Wall.Create(doc, Line.CreateBound(a, b), wallType.Id, level.Id, height, 0.0, false, false);
            if (w == null) throw new Exception("Wall.Create returned null for " + P("a", a) + " " + P("b", b));
            _wallCount++;
            Log("WALL id=" + w.Id.IntegerValue + " " + P("a", a) + " " + P("b", b) + " height=" + F(height));
        }

        private static CurveArray RectCurveArray(double x0, double y0, double x1, double y1)
        {
            CurveArray ca = new CurveArray();
            XYZ a = new XYZ(x0, y0, 0), b = new XYZ(x1, y0, 0), c = new XYZ(x1, y1, 0), d = new XYZ(x0, y1, 0);
            ca.Append(Line.CreateBound(a, b));
            ca.Append(Line.CreateBound(b, c));
            ca.Append(Line.CreateBound(c, d));
            ca.Append(Line.CreateBound(d, a));
            return ca;
        }

        private static void AddRectangleFloor(Document doc, FloorType floorType, ElementId levelId, double x0, double y0, double x1, double y1)
        {
            Floor f = doc.Create.NewFloor(RectCurveArray(x0, y0, x1, y1), floorType, doc.GetElement(levelId) as Level, false);
            if (f == null) throw new Exception("NewFloor returned null");
            _floorCount++;
            Log("FLOOR id=" + f.Id.IntegerValue + " rect=(" + F(x0) + "," + F(y0) + ")-(" + F(x1) + "," + F(y1) + ")");
        }

        private static CurveLoop RectLoop(double x0, double y0, double x1, double y1)
        {
            XYZ a = new XYZ(x0, y0, 0), b = new XYZ(x1, y0, 0), c = new XYZ(x1, y1, 0), d = new XYZ(x0, y1, 0);
            return CurveLoop.Create(new List<Curve>
            {
                Line.CreateBound(a, b), Line.CreateBound(b, c),
                Line.CreateBound(c, d), Line.CreateBound(d, a)
            });
        }

        private static void AddDirectShapeBox(Document doc, string name, string typeName, BuiltInCategory category,
            double x0, double y0, double x1, double y1, double z0, double height)
        {
            List<CurveLoop> loops = new List<CurveLoop> { RectLoop(x0, y0, x1, y1) };
            Solid solid = GeometryCreationUtilities.CreateExtrusionGeometry(loops, XYZ.BasisZ, height);
            if (z0 != 0)
                solid = SolidUtils.CreateTransformed(solid, Transform.CreateTranslation(new XYZ(0, 0, z0)));
            Category cat = Category.GetCategory(doc, category);
            DirectShape ds = DirectShape.CreateElement(doc, cat.Id);
            ds.SetShape(new List<GeometryObject> { solid });
            try { ds.SetName(name); } catch { }
            try
            {
                Parameter typeParam = ds.get_Parameter(BuiltInParameter.ALL_MODEL_TYPE_NAME);
                if (typeParam != null && typeParam.StorageType == StorageType.String) typeParam.Set(typeName);
            }
            catch { }
            if (category == BuiltInCategory.OST_Floors) _floorCount++;
            else _plinthCount++;
            Log("DIRECT_SHAPE id=" + ds.Id.IntegerValue + " name=" + name + " category=" + cat.Name +
                " rect=(" + F(x0) + "," + F(y0) + ")-(" + F(x1) + "," + F(y1) + ") z0=" + F(z0) + " h=" + F(height));
        }

        private static ViewPlan MakePlan(Document doc, string name, int scale, bool cropActive, Rect crop)
        {
            ViewPlan view = null;
            InTx(doc, "1117: create view " + name, delegate
            {
                view = ViewPlan.Create(doc, _floorPlanType, _level1);
                view.Name = name;
                view.Scale = scale;
                if (crop != null)
                {
                    view.CropBoxActive = true;
                    BoundingBoxXYZ cb = view.CropBox;
                    double zmin = cb.Min.Z, zmax = cb.Max.Z;
                    cb.Min = new XYZ(crop.XMin, crop.YMin, zmin);
                    cb.Max = new XYZ(crop.XMax, crop.YMax, zmax);
                    view.CropBox = cb;
                    view.CropBoxVisible = true;
                }
                view.CropBoxActive = cropActive;
            });
            Log("PLAN_CREATED id=" + view.Id.IntegerValue + " name=" + view.Name + " scale=" + view.Scale +
                " cropActive=" + view.CropBoxActive + " " + DescribeCropBox(view));
            return view;
        }

        private static string DescribeCropBox(View view)
        {
            try
            {
                BoundingBoxXYZ b = view.CropBox;
                return "cropBox.Min=(" + F(b.Min.X) + "," + F(b.Min.Y) + "," + F(b.Min.Z) + ") Max=(" +
                       F(b.Max.X) + "," + F(b.Max.Y) + "," + F(b.Max.Z) + ") " +
                       P("origin", b.Transform.Origin) + " " + P("viewOrigin", view.Origin);
            }
            catch (Exception ex) { return "cropBox=<" + ex.Message + ">"; }
        }

        private static ViewSection MakeSection(Document doc)
        {
            ViewSection view = null;
            BoundingBoxXYZ box = new BoundingBoxXYZ();
            Transform tr = Transform.CreateRotationAtPoint(XYZ.BasisX, Math.PI / 2.0, new XYZ(0, 10, 0));
            box.Transform = tr;
            box.Min = new XYZ(-30, -2, 0);
            box.Max = new XYZ(80, 26, 40);
            Log("SECTION_BOX_REQUEST " + P("origin", tr.Origin) + " " + P("basisX", tr.BasisX) + " " +
                P("basisY", tr.BasisY) + " " + P("basisZ", tr.BasisZ) +
                " Min=(-30,-2,0) Max=(80,26,40)");
            InTx(doc, "1117: create original section through hall", delegate
            {
                view = ViewSection.CreateSection(doc, _sectionType, box);
                if (view == null) throw new Exception("ViewSection.CreateSection returned null");
                view.Name = "1117 B1 Section through Hall 1-100";
                view.Scale = 100;
                view.CropBoxActive = true;
                WidenActiveCrop(view, -50, -40, 170, 100);
            });
            Log("SECTION_CREATED id=" + view.Id.IntegerValue + " name=" + view.Name + " scale=" + view.Scale +
                " cropActive=" + view.CropBoxActive + " " + P("origin", view.Origin) + " " +
                P("dir", view.ViewDirection) + " " + P("up", view.UpDirection) + " " + P("right", view.RightDirection) +
                " " + DescribeCropBox(view));
            return view;
        }

        private static ViewSection MakeElevation(Document doc, string name, XYZ site, XYZ toward,
            ViewPlan hostPlan)
        {
            ElevationMarker marker = null;
            var made = new List<ViewSection>();
            InTx(doc, "1117: elevation candidate directions at " + F(site.X) + "," + F(site.Y), delegate
            {
                marker = ElevationMarker.CreateElevationMarker(doc, _elevationType, site, 100);
                if (marker == null) throw new Exception("CreateElevationMarker returned null");
                Log("ELEVATION_MARKER max=" + marker.MaximumViewCount + " current=" + marker.CurrentViewCount);
                for (int i = 0; i < marker.MaximumViewCount; i++)
                {
                    if (!marker.IsAvailableIndex(i)) continue;
                    ViewSection v = marker.CreateElevation(doc, hostPlan.Id, i);
                    if (v != null) made.Add(v);
                }
            });
            if (made.Count == 0) throw new Exception("No elevation candidates created");
            ViewSection chosen = null;
            double best = double.NegativeInfinity;
            foreach (ViewSection v in made)
            {
                XYZ toTarget = new XYZ(toward.X - site.X, toward.Y - site.Y, 0);
                double dot = v.ViewDirection.DotProduct(toTarget);
                Log("ELEVATION_CANDIDATE id=" + v.Id.IntegerValue + " name=" + v.Name + " " +
                    P("origin", v.Origin) + " " + P("dir", v.ViewDirection) + " dot=" + F(dot) +
                    " " + DescribeCropBox(v));
                if (dot > best) { best = dot; chosen = v; }
            }
            if (chosen == null || best <= 0.1) throw new Exception("No inward-facing elevation direction found at " + P("site", site));
            InTx(doc, "1117: name inward elevation and delete other directions", delegate
            {
                foreach (ViewSection v in made)
                {
                    if (v.Id.IntegerValue != chosen.Id.IntegerValue)
                        doc.Delete(v.Id);
                }
                chosen.Name = name;
                chosen.Scale = 100;
                chosen.CropBoxActive = true;
                WidenActiveCrop(chosen, -60, -40, 150, 70);
            });
            Log("ELEVATION_CREATED id=" + chosen.Id.IntegerValue + " name=" + chosen.Name + " scale=" + chosen.Scale +
                " cropActive=" + chosen.CropBoxActive + " " + P("origin", chosen.Origin) + " " +
                P("dir", chosen.ViewDirection) + " " + DescribeCropBox(chosen));
            return chosen;
        }

        private static void WidenActiveCrop(View view, double xmin, double ymin, double xmax, double ymax)
        {
            BoundingBoxXYZ cb = view.CropBox;
            double zmin = cb.Min.Z, zmax = cb.Max.Z;
            cb.Min = new XYZ(xmin, ymin, zmin);
            cb.Max = new XYZ(xmax, ymax, zmax);
            view.CropBox = cb;
            Log("CROP_WIDENED view=" + view.Name + " requested=(" + F(xmin) + "," + F(ymin) + "," + F(xmax) + "," + F(ymax) + ") " + DescribeCropBox(view));
        }

        private static void ConfigureAnnotationCrop(Document doc, ViewPlan view, string side,
            AnnotationOffsets offsets, XYZ annotationPoint, string annotationText)
        {
            InTx(doc, "1117: annotation crop " + side + " wide", delegate
            {
                if (view.Scale != 100) view.Scale = 100;
                ViewCropRegionShapeManager mgr = view.GetCropRegionShapeManager();
                if (!mgr.CanHaveAnnotationCrop) throw new Exception("CanHaveAnnotationCrop false for " + view.Name);
                mgr.LeftAnnotationCropOffset = offsets.Left;
                mgr.RightAnnotationCropOffset = offsets.Right;
                mgr.TopAnnotationCropOffset = offsets.Top;
                mgr.BottomAnnotationCropOffset = offsets.Bottom;
                Parameter p = view.get_Parameter(BuiltInParameter.VIEWER_ANNOTATION_CROP_ACTIVE);
                if (p == null) throw new Exception("VIEWER_ANNOTATION_CROP_ACTIVE parameter missing");
                if (p.IsReadOnly) throw new Exception("VIEWER_ANNOTATION_CROP_ACTIVE is read-only");
                p.Set(1);
                // Put a real annotation outside the model crop but inside the widened annotation crop.
                ElementId textTypeId = doc.GetDefaultElementTypeId(ElementTypeGroup.TextNoteType);
                TextNoteOptions opts = new TextNoteOptions(textTypeId);
                opts.HorizontalAlignment = HorizontalTextAlignment.Left;
                TextNote note = TextNote.Create(doc, view.Id, annotationPoint, annotationText, opts);
                if (note == null) throw new Exception("Annotation TextNote.Create returned null");
            });
            Log("ANNOTATION_CROP_SET view=" + view.Name + " side=" + side + " active=" + AnnotationCropActive(view) +
                " offsets=(" + F(offsets.Left) + "," + F(offsets.Right) + "," + F(offsets.Top) + "," + F(offsets.Bottom) + ")" +
                " noteAt=" + P("p", annotationPoint));
        }

        private static int AnnotationCropActive(View view)
        {
            Parameter p = view.get_Parameter(BuiltInParameter.VIEWER_ANNOTATION_CROP_ACTIVE);
            if (p == null) return -1;
            try { return p.AsInteger(); }
            catch { return -1; }
        }

        private static void PlaceViewports(Document doc, ViewSheet sheet, List<ViewportDef> defs)
        {
            double[] colX = { 2.2, 5.4, 8.6 };
            double[] rowY = { 8.0, 6.2, 4.4, 2.6, 0.8 };
            foreach (ViewportDef def in defs)
            {
                Viewport vp = null;
                InTx(doc, "1117: place viewport " + def.Label, delegate
                {
                    if (!def.View.CanBePrinted) throw new Exception("View is not printable: " + def.View.Name);
                    XYZ pt = new XYZ(colX[def.Col], rowY[def.Row], 0);
                    vp = Viewport.Create(doc, sheet.Id, def.View.Id, pt);
                    if (vp == null) throw new Exception("Viewport.Create returned null");
                    if (def.Rotation != ViewportRotation.None) vp.Rotation = def.Rotation;
                    // A viewport title would enlarge GetBoxOutline beyond the view/crop extents
                    // and confound the centre comparison. Hide the viewport label on its type.
                    Element type = doc.GetElement(vp.GetTypeId());
                    Parameter showLabel = type == null ? null : type.get_Parameter(BuiltInParameter.VIEWPORT_ATTR_SHOW_LABEL);
                    if (showLabel == null || showLabel.IsReadOnly)
                        throw new Exception("VIEWPORT_ATTR_SHOW_LABEL is missing or read-only on " + (type == null ? "<null>" : type.Id.ToString()));
                    if (!showLabel.Set(0)) throw new Exception("VIEWPORT_ATTR_SHOW_LABEL could not be set to 0");
                    vp.SetBoxCenter(pt);
                    Log("VIEWPORT_TITLE_HIDDEN type=" + type.Id.IntegerValue + " showLabel=" + showLabel.AsInteger());
                });
                def.ViewportId = vp.Id.IntegerValue;
                Outline o = vp.GetBoxOutline();
                XYZ c = vp.GetBoxCenter();
                Log("VIEWPORT_PLACED id=" + vp.Id.IntegerValue + " label=" + def.Label + " view=" + vp.ViewId.IntegerValue +
                    " sheet=" + vp.SheetId.IntegerValue + " rotation=" + vp.Rotation + " scale=" + def.View.Scale +
                    " " + P("boxCenter", c) + " outlineMin=(" + F(o.MinimumPoint.X) + "," + F(o.MinimumPoint.Y) + "," + F(o.MinimumPoint.Z) +
                    ") outlineMax=(" + F(o.MaximumPoint.X) + "," + F(o.MaximumPoint.Y) + "," + F(o.MaximumPoint.Z) + ")");
            }
        }

        private static void AddSheetLabels(Document doc, ViewSheet sheet, List<CaseDef> cases)
        {
            string w = _wallWidth.ToString("0.###", CultureInfo.InvariantCulture);
            try
            {
                InTx(doc, "1117: sheet labels only (no title block elements)", delegate
                {
                    ElementId textTypeId = doc.GetDefaultElementTypeId(ElementTypeGroup.TextNoteType);
                    TextNoteOptions opts = new TextNoteOptions(textTypeId);
                    opts.HorizontalAlignment = HorizontalTextAlignment.Left;
                    TextNote.Create(doc, sheet.Id, new XYZ(0.55, 9.45, 0),
                        "rvt-rs issue 1117 - synthetic viewport observation sheet (original fixture; not a real project)",
                        opts);
                    TextNote.Create(doc, sheet.Id, new XYZ(0.55, 9.12, 0),
                        "Generated in Revit " + _fullApp.VersionNumber + " with no template file; masonry wall type width " + w +
                        " ft; all viewports below were placed and measured through the Revit API.",
                        opts);
                    string[] rows =
                    {
                        "A  PLAN, CROP ON, OFF ORIGIN  1:100 / 1:50 / 1:100  [API GetBoxOutline, GetBoxCenter, Rotation, Scale, CropBoxActive, CropBox, Outline]",
                        "B  SECTION + TWO ELEVATIONS, CROP ON  1:100  (B1 section; B2/B3 true ElevationMarker views)",
                        "C  PLAN, CROP REGION OFF  1:100 / 1:50 / 1:75",
                        "D  TURNED ON SHEET  D1 Clockwise / D2 Counterclockwise (both 1:100, crop on, off origin)",
                        "E  ANNOTATION CROP ON, ONE WIDE SIDE  1:100  E1 LEFT +0.25 ft; E2 RIGHT +0.35 ft; E3 TOP +0.30 ft (other sides 0.04 ft)"
                    };
                    double[] rowTop = { 8.92, 7.12, 5.32, 3.52, 1.72 };
                    for (int i = 0; i < rows.Length; i++)
                        TextNote.Create(doc, sheet.Id, new XYZ(0.55, rowTop[i], 0), rows[i], opts);
                    TextNote.Create(doc, sheet.Id, new XYZ(0.55, 0.05, 0),
                        "Public-safe synthetic massing for triangulating viewport sheet centers: no linked models, no loaded families, no Autodesk title block. API truth and this model are Apache-2.0.",
                        opts);
                });
                Log("SHEET_LABELS_OK");
            }
            catch (Exception ex) { Log("SHEET_LABELS_WARNING " + ex.Message); }
        }

        private static Dictionary<string, object> BuildTruth(Document doc, ViewSheet sheet, List<ViewportDef> defs, List<CaseDef> cases)
        {
            Dictionary<string, object> root = new Dictionary<string, object>();
            root["schema"] = "rvt-rs-1117-viewports-api-truth/1";
            root["issue"] = 1117;
            root["issue_url"] = "https://github.com/DrunkOnJava/rvt-rs/issues/1117";
            root["generated_utc"] = DateTime.UtcNow.ToString("o");
            root["generator"] = "RvtViews1117, original C# add-in; built in-memory model from NewProjectDocument(UnitSystem.Imperial), no template file";
            root["units"] = new Dictionary<string, object>
            {
                { "Revit_API_length", "decimal feet (Revit internal model length)" },
                { "View_Outline", "paper-space decimal feet" },
                { "Viewport_GetBoxOutline", "sheet decimal feet" },
                { "Viewport_GetBoxCenter", "sheet decimal feet" },
                { "AnnotationCropOffsets", "paper-space decimal feet (multiply by view.Scale for model extents)" },
                { "CropBox_Min_Max", "in the coordinate system of CropBox.Transform" }
            };
            root["field_notes"] = new Dictionary<string, object>
            {
                { "GetBoxOutline", "direct Viewport.GetBoxOutline(): MinimumPoint and MaximumPoint" },
                { "GetBoxCenter", "direct Viewport.GetBoxCenter() [x,y,z] in sheet feet" },
                { "Rotation", "direct Viewport.Rotation enum name; RotationCode is its numeric value" },
                { "Scale", "direct View.Scale denominator (1:Scale)" },
                { "CropBoxActive", "direct View.CropBoxActive" },
                { "CropBox", "direct View.CropBox: Min, Max, and Transform basis/origin" },
                { "Outline", "direct View.Outline BoundingBoxUV: Min and Max as [U,V] in paper feet" },
                { "ViewOrigin", "direct View.Origin in model feet, recorded for context and not a requested rvt-views field" },
                { "ViewDirection_UpDirection_RightDirection", "direct View properties in model coordinates" },
                { "AnnotationCropActive", "readback from built-in parameter VIEWER_ANNOTATION_CROP_ACTIVE; 1 means on" },
                { "AnnotationCropOffsets", "readback from ViewCropRegionShapeManager; Left,Right,Top,Bottom in paper feet" },
                { "ViewportTitleVisible", "readback of VIEWPORT_ATTR_SHOW_LABEL on the viewport type; set to false on this fixture so titles do not enlarge the measured viewport box" }
            };

            root["revit"] = new Dictionary<string, object>
            {
                { "version_number", doc.Application.VersionNumber },
                { "version_build", doc.Application.VersionBuild },
                { "version_name", doc.Application.VersionName }
            };
            ProjectInfo pi = doc.ProjectInformation;
            root["document"] = new Dictionary<string, object>
            {
                { "title_at_observation", doc.Title },
                { "path_at_observation", doc.PathName },
                { "project_name", pi.Name },
                { "project_number", pi.Number },
                { "author", pi.Author },
                { "building_name", pi.BuildingName },
                { "client_name", pi.ClientName },
                { "organization_name", pi.OrganizationName },
                { "organization_description", pi.OrganizationDescription },
                { "status", pi.Status },
                { "issue_date", pi.IssueDate },
                { "display_unit_system", doc.DisplayUnitSystem.ToString() },
                { "model_generation", "Application.NewProjectDocument(UnitSystem.Imperial) without loading a template file; levels, named wall/floor types, walls, floors, optional plinth, views, annotations, viewports and sheet created by this generator; no Autodesk title block, family load or linked document was used" },
                { "geometry_summary", new Dictionary<string, object>
                    {
                        { "levels", new List<object> { "1117 L1 - Exhibit Floor (0 ft)", "1117 L2 - Overlook Datum (12 ft)" } },
                        { "wall_count", _wallCount },
                        { "floor_count", _floorCount },
                        { "direct_shape_plinth_count", _plinthCount },
                        { "masonry_wall_type_width_ft", _wallWidth }
                    }
                }
            };
            root["sheet"] = new Dictionary<string, object>
            {
                { "id", sheet.Id.IntegerValue },
                { "sheet_number", sheet.SheetNumber },
                { "name", sheet.Name },
                { "title_block_ids", TitleBlockIds(doc, sheet).Select(x => (object)x).ToList() },
                { "title_block_none", TitleBlockIds(doc, sheet).Count == 0 },
                { "viewport_count", defs.Count },
                { "api_GetAllViewports", sheet.GetAllViewports().Select(id => (object)id.IntegerValue).ToList() }
            };

            List<object> caseList = new List<object>();
            foreach (CaseDef c in cases)
            {
                List<object> ids = new List<object>();
                foreach (ViewportDef d in defs.Where(x => x.CaseId == c.Id))
                    ids.Add(d.ViewportId);
                caseList.Add(new Dictionary<string, object>
                {
                    { "id", c.Id }, { "description", c.Name }, { "viewport_ids", ids }
                });
            }
            root["cases"] = caseList;

            List<object> records = new List<object>();
            foreach (ViewportDef def in defs)
            {
                Viewport vp = doc.GetElement(new ElementId(def.ViewportId)) as Viewport;
                if (vp == null) throw new Exception("Placed viewport missing: " + def.Label);
                View v = def.View;
                Outline o = vp.GetBoxOutline();
                XYZ bc = vp.GetBoxCenter();
                BoundingBoxXYZ cb = v.CropBox;
                Dictionary<string, object> r = new Dictionary<string, object>();
                r["label"] = def.Label;
                r["case_id"] = def.CaseId;
                r["id"] = vp.Id.IntegerValue;
                r["sheet_id"] = vp.SheetId.IntegerValue;
                r["view_id"] = vp.ViewId.IntegerValue;
                r["GetBoxOutline"] = new Dictionary<string, object>
                {
                    { "MinimumPoint", V3(o.MinimumPoint) },
                    { "MaximumPoint", V3(o.MaximumPoint) }
                };
                r["GetBoxCenter"] = V3(bc);
                r["GetBoxCenter_xy_ft"] = new List<object> { bc.X, bc.Y };
                r["Rotation"] = vp.Rotation.ToString();
                r["RotationCode"] = (int)vp.Rotation;
                r["ViewType"] = v.GetType().Name;
                r["ViewName"] = v.Name;
                r["Scale"] = v.Scale;
                r["CropBoxActive"] = v.CropBoxActive;
                r["CropBoxVisible"] = v.CropBoxVisible;
                r["CropBox"] = new Dictionary<string, object>
                {
                    { "Min", V3(cb.Min) }, { "Max", V3(cb.Max) }, { "Transform", TransformInfo(cb.Transform) }
                };
                try { r["Outline"] = ViewOutlineInfo(v.Outline); }
                catch (Exception ex) { r["Outline"] = new Dictionary<string, object> { { "error", ex.Message } }; }
                r["ViewOrigin"] = V3(v.Origin);
                r["ViewDirection"] = V3(v.ViewDirection);
                r["UpDirection"] = V3(v.UpDirection);
                r["RightDirection"] = V3(v.RightDirection);
                r["AnnotationCropActive"] = AnnotationCropActive(v);
                Dictionary<string, object> aoffs = new Dictionary<string, object>();
                try
                {
                    ViewCropRegionShapeManager mgr = v.GetCropRegionShapeManager();
                    aoffs["Left"] = mgr.LeftAnnotationCropOffset;
                    aoffs["Right"] = mgr.RightAnnotationCropOffset;
                    aoffs["Top"] = mgr.TopAnnotationCropOffset;
                    aoffs["Bottom"] = mgr.BottomAnnotationCropOffset;
                }
                catch (Exception ex) { aoffs["error"] = ex.Message; }
                r["AnnotationCropOffsets"] = aoffs;
                Element vpType = doc.GetElement(vp.GetTypeId());
                Parameter title = vpType == null ? null : vpType.get_Parameter(BuiltInParameter.VIEWPORT_ATTR_SHOW_LABEL);
                r["ViewportTitleVisible"] = title == null ? (object)null : (title.AsInteger() != 0);
                records.Add(r);
            }
            root["viewports"] = records;
            return root;
        }

        private class Rect
        {
            public readonly double XMin, YMin, XMax, YMax;
            public Rect(double xmin, double ymin, double xmax, double ymax)
            { XMin = xmin; YMin = ymin; XMax = xmax; YMax = ymax; }
        }

        private class ViewportDef
        {
            public string Label, CaseId;
            public View View;
            public int Col, Row;
            public ViewportRotation Rotation = ViewportRotation.None;
            public int ViewportId;
        }

        private class CaseDef { public string Id, Name; }

        private class AnnotationOffsets { public double Left, Right, Top, Bottom; }
    }
}
