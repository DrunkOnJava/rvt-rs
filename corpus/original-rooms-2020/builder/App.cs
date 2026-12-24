using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Architecture;
using Autodesk.Revit.DB.IFC;
using Autodesk.Revit.UI;
using Autodesk.Revit.UI.Events;

namespace RvtRs1983RoomFixtureBuilder
{
    // Original rvt-rs #1983 fixture, built only through the installed Revit 2020 API.
    // No Autodesk sample or family is opened: Application.NewProjectDocument(UnitSystem.Metric)
    // seeds a blank project. One closed outer rectangle of four walls is divided by an
    // L-shaped interior partition (two walls) into a non-rectangular L-shaped room and a
    // rectangular control room. The add-in saves the RVT, reopens it, reads the rooms and
    // their boundary segments back, then performs Revit's own IFC4 export.
    public class App : IExternalApplication
    {
        private const double MmPerFoot = 304.8;
        private static string _dir;
        private static string _outDir;
        private static string _log;
        private static bool _started;

        private sealed class WarningSwallower : IFailuresPreprocessor
        {
            public FailureProcessingResult PreprocessFailures(FailuresAccessor a)
            {
                try
                {
                    foreach (var m in a.GetFailureMessages())
                    {
                        var sev = m.GetSeverity();
                        string txt = "";
                        try { txt = m.GetDescriptionText(); } catch { }
                        if (sev == FailureSeverity.Warning)
                        {
                            Log("WARNING_SUPPRESSED " + txt);
                            a.DeleteWarning(m);
                        }
                        else
                        {
                            Log("ERROR_SEEN " + sev + " " + txt);
                        }
                    }
                }
                catch (Exception ex) { Log("FAILURES_PREPROCESSOR warn " + ex.Message); }
                return FailureProcessingResult.Continue;
            }
        }

        private static void AttachFailureHandler(Transaction tx)
        {
            var fho = tx.GetFailureHandlingOptions();
            fho.SetFailuresPreprocessor(new WarningSwallower());
            fho.SetForcedModalHandling(false);
            tx.SetFailureHandlingOptions(fho);
        }

        public Result OnStartup(UIControlledApplication application)
        {
            _dir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            var job = Path.Combine(_dir, "job.txt");
            try
            {
                File.AppendAllText(Path.Combine(_dir, "startup.log"),
                    DateTime.UtcNow.ToString("o") + " STARTUP dir=" + _dir + Environment.NewLine);
                if (!File.Exists(job)) return Result.Succeeded;
                var cfg = File.ReadAllLines(job).Where(x => x.Contains("=") && !x.StartsWith("#"))
                    .Select(x => x.Split(new[] { '=' }, 2))
                    .ToDictionary(x => x[0].Trim(), x => x[1].Trim(), StringComparer.OrdinalIgnoreCase);
                _outDir = cfg["outdir"];
                Directory.CreateDirectory(_outDir);
                _log = Path.Combine(_outDir, "build.log");
                File.WriteAllText(_log, "", Encoding.UTF8);
                application.Idling += OnIdling;
            }
            catch (Exception ex)
            {
                try { File.AppendAllText(Path.Combine(_dir ?? Path.GetTempPath(), "startup-error.log"), ex.ToString()); } catch { }
            }
            return Result.Succeeded;
        }

        public Result OnShutdown(UIControlledApplication application) { return Result.Succeeded; }

        private static void Log(string s)
        {
            try { File.AppendAllText(_log, DateTime.Now.ToString("HH:mm:ss.fff") + " " + s + Environment.NewLine, Encoding.UTF8); } catch { }
        }

        private static string Inv(double v, double scale)
        {
            return (v * scale).ToString("0.###", CultureInfo.InvariantCulture);
        }

        private static double M(double mm) { return mm / MmPerFoot; }
        private static XYZ P(double xmm, double ymm, double zmm) { return new XYZ(M(xmm), M(ymm), M(zmm)); }

        private static void OnIdling(object sender, IdlingEventArgs args)
        {
            if (_started) return;
            _started = true;
            string error = null;
            try
            {
                var uiApp = sender as UIApplication;
                if (uiApp == null) throw new Exception("Idling sender was not UIApplication");
                Build(uiApp.Application);
            }
            catch (Exception ex)
            {
                error = ex.ToString();
                Log("FATAL " + error);
            }
            finally
            {
                try
                {
                    File.WriteAllText(Path.Combine(_outDir, "done.txt"),
                        (error == null ? "OK" : "ERROR: " + error) + Environment.NewLine + DateTime.UtcNow.ToString("o") + Environment.NewLine,
                        Encoding.UTF8);
                }
                catch { }
            }
        }

        private static void Build(Application app)
        {
            Log("START revit version=" + app.VersionNumber + " build=" + app.VersionBuild + " name=" + app.VersionName + " subversion=" + app.SubVersionNumber);
            Log("CLR=" + Environment.Version + " OSVersion=" + Environment.OSVersion + " username=" + app.Username);
            var stem = "rooms-lshape-2020";
            var rvtOut = Path.Combine(_outDir, stem + ".rvt");
            if (File.Exists(rvtOut)) File.Delete(rvtOut);

            // Blank project document seeded by Revit itself (no sample or template file opened).
            var doc = app.NewProjectDocument(UnitSystem.Metric);
            if (doc == null) throw new Exception("NewProjectDocument returned null");
            Log("NEWDOC title=" + doc.Title + " path=" + doc.PathName + " unitSystem=" + doc.DisplayUnitSystem);

            try
            {
                using (var tx = new Transaction(doc, "rvt-rs 1983 original L-shaped room fixture"))
                {
                    tx.Start();
                    AttachFailureHandler(tx);
                    var levels = new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>()
                        .OrderBy(l => l.Elevation).ToList();
                    Log("LEVELS count=" + levels.Count + " : " + string.Join(" | ", levels.Select(l => l.Id.IntegerValue + ":" + l.Name + ":" + l.Elevation.ToString("R"))));
                    var level = levels.FirstOrDefault();
                    if (level == null)
                    {
                        level = Level.Create(doc, 0.0);
                        level.Name = "Level 0 - Ground";
                        Log("CREATED_LEVEL id=" + level.Id.IntegerValue + " name=" + level.Name);
                    }

                    var allWallTypes = new FilteredElementCollector(doc).OfClass(typeof(WallType)).Cast<WallType>().ToList();
                    Log("WALL_TYPES count=" + allWallTypes.Count + " : " + string.Join(" | ", allWallTypes.Select(t => t.Id.IntegerValue + ":" + t.Name + ":" + t.Kind)));
                    var baseType = allWallTypes.FirstOrDefault(t => t.Kind == WallKind.Basic);
                    if (baseType == null) throw new Exception("No basic WallType in NewProjectDocument");
                    Log("BASE_WALL_TYPE id=" + baseType.Id.IntegerValue + " name=" + baseType.Name);
                    var widthParam = baseType.get_Parameter(BuiltInParameter.WALL_ATTR_WIDTH_PARAM);
                    if (widthParam != null) Log("BASE_WALL_TYPE width_ft=" + widthParam.AsDouble().ToString("R") + " (mm=" + Inv(widthParam.AsDouble(), MmPerFoot) + ")");
                    var rbTypeParam = baseType.get_Parameter(BuiltInParameter.WALL_ATTR_ROOM_BOUNDING);
                    if (rbTypeParam != null) Log("BASE_WALL_TYPE room_bounding=" + rbTypeParam.AsInteger());

                    // Outer closed loop, centre lines: (0,0) -> (14000,0) -> (14000,10000) -> (0,10000) -> (0,0), mm.
                    // Interior partition: (5000,0) -> (5000,6000) -> (14000,6000), joined to the loop at both ends.
                    // The partition leaves an L-shaped room (x<5000 or y>6000) and a rectangular control room (x>5000, y<6000).
                    var specs = new[]
                    {
                        new { Role = "Outer-South", Mark = "R1983-Outer-South", X1 = 0.0, Y1 = 0.0, X2 = 14000.0, Y2 = 0.0 },
                        new { Role = "Outer-East", Mark = "R1983-Outer-East", X1 = 14000.0, Y1 = 0.0, X2 = 14000.0, Y2 = 10000.0 },
                        new { Role = "Outer-North", Mark = "R1983-Outer-North", X1 = 14000.0, Y1 = 10000.0, X2 = 0.0, Y2 = 10000.0 },
                        new { Role = "Outer-West", Mark = "R1983-Outer-West", X1 = 0.0, Y1 = 10000.0, X2 = 0.0, Y2 = 0.0 },
                        new { Role = "Interior-A", Mark = "R1983-Interior-A", X1 = 5000.0, Y1 = 0.0, X2 = 5000.0, Y2 = 6000.0 },
                        new { Role = "Interior-B", Mark = "R1983-Interior-B", X1 = 5000.0, Y1 = 6000.0, X2 = 14000.0, Y2 = 6000.0 }
                    };
                    var walls = new List<Wall>();
                    foreach (var ws in specs)
                    {
                        var line = Line.CreateBound(P(ws.X1, ws.Y1, 0), P(ws.X2, ws.Y2, 0));
                        var wall = Wall.Create(doc, line, baseType.Id, level.Id, M(3000.0), 0.0, false, false);
                        if (wall == null) throw new Exception("Wall.Create returned null for " + ws.Role);
                        var markParam = wall.get_Parameter(BuiltInParameter.ALL_MODEL_MARK);
                        if (markParam != null) markParam.Set(ws.Mark);
                        var rbInst = wall.get_Parameter(BuiltInParameter.WALL_ATTR_ROOM_BOUNDING);
                        if (rbInst != null && !rbInst.IsReadOnly)
                        {
                            rbInst.Set(1);
                            Log("ROOM_BOUNDING_SET " + ws.Role + " now=" + rbInst.AsInteger());
                        }
                        walls.Add(wall);
                        Log("CREATED_WALL role=" + ws.Role + " id=" + wall.Id.IntegerValue + " type=" + wall.WallType.Name
                            + " start_mm=(" + ws.X1 + "," + ws.Y1 + ") end_mm=(" + ws.X2 + "," + ws.Y2 + ") height_ft=" + M(3000.0).ToString("R"));
                    }
                    doc.Regenerate();

                    // Room in the L-shaped region: point (2500, 5000) mm. Control room: point (9500, 3000) mm.
                    var room = doc.Create.NewRoom(level, new UV(M(2500.0), M(5000.0)));
                    if (room == null) throw new Exception("NewRoom(level, UV) returned null for L-shaped room");
                    Log("CREATED_ROOM L id=" + room.Id.IntegerValue + " uniqueId=" + room.UniqueId + " area_ft2=" + room.Area.ToString("R"));
                    var room2 = doc.Create.NewRoom(level, new UV(M(9500.0), M(3000.0)));
                    if (room2 == null) throw new Exception("NewRoom(level, UV) returned null for control room");
                    Log("CREATED_ROOM Control id=" + room2.Id.IntegerValue + " uniqueId=" + room2.UniqueId + " area_ft2=" + room2.Area.ToString("R"));

                    SetRoomTags(room, "101", "L-Shaped Gallery");
                    SetRoomTags(room2, "102", "East Studio");

                    var pi = doc.ProjectInformation;
                    pi.Name = "rvt-rs 1983 - original L-shaped room fixture";
                    pi.Number = "RVT-RS-1983-1";
                    pi.Author = "WallanceLee";
                    pi.OrganizationName = "rvt-rs contributors";
                    pi.Status = "Original API-created fixture for rvt-rs issue #1983";
                    pi.BuildingName = "rvt-rs 1983 fixture building";
                    pi.OrganizationDescription = "Original fixture built through the Revit 2020 API";

                    var txResult = tx.Commit();
                    Log("BUILD_TX_COMMIT " + txResult);
                }

                var so = new SaveAsOptions { OverwriteExistingFile = true, Compact = true };
                doc.SaveAs(rvtOut, so);
                Log("SAVED " + rvtOut + " exists=" + File.Exists(rvtOut) + " size=" + (File.Exists(rvtOut) ? new FileInfo(rvtOut).Length.ToString() : "0"));
            }
            finally
            {
                try { doc.Close(false); Log("CLOSED built doc"); } catch (Exception ex) { Log("CLOSE_BUILT_ERROR " + ex.Message); }
            }

            var info = BasicFileInfo.Extract(rvtOut);
            Log("BASICFILEINFO username=" + info.Username + " format=" + info.Format + " isWorkshared=" + info.IsWorkshared
                + " isSavedInCurrentVersion=" + info.IsSavedInCurrentVersion + " isSavedInLaterVersion=" + info.IsSavedInLaterVersion + " language=" + info.LanguageWhenSaved
                + " isInProgress=" + info.IsInProgress + " isCentral=" + info.IsCentral);

            // Reopen the on-disk RVT, read the stored rooms/boundaries back, then export IFC4 from it.
            var reopened = app.OpenDocumentFile(rvtOut);
            if (reopened == null) throw new Exception("OpenDocumentFile returned null for " + rvtOut);
            try
            {
                Log("REOPENED " + rvtOut);
                DumpRooms(reopened, "READBACK");
                ExportIfc(reopened, stem);
            }
            finally
            {
                try { reopened.Close(false); Log("CLOSED reopened doc"); } catch (Exception ex) { Log("CLOSE_REOPENED_ERROR " + ex.Message); }
            }
            Log("DONE_OK");
        }

        private static void SetRoomTags(Room room, string number, string name)
        {
            var pn = room.get_Parameter(BuiltInParameter.ROOM_NUMBER);
            if (pn == null) throw new Exception("ROOM_NUMBER parameter is null");
            if (!pn.Set(number)) throw new Exception("Could not set room number " + number);
            var pm = room.get_Parameter(BuiltInParameter.ROOM_NAME);
            if (pm == null) throw new Exception("ROOM_NAME parameter is null");
            if (!pm.Set(name)) throw new Exception("Could not set room name " + name);
            Log("TAGGED_ROOM id=" + room.Id.IntegerValue + " number=" + room.Number + " name=" + room.Name);
        }

        private static void DumpRooms(Document doc, string tag)
        {
            // Revit 2020 rejects OfClass(typeof(Room)); enumerate native SpatialElements and keep Rooms.
            var rooms = new FilteredElementCollector(doc).OfClass(typeof(SpatialElement)).Cast<SpatialElement>()
                .OfType<Room>().OrderBy(r => r.Id.IntegerValue).ToList();
            Log(tag + " ROOMS count=" + rooms.Count);
            var opts = new SpatialElementBoundaryOptions();
            opts.SpatialElementBoundaryLocation = SpatialElementBoundaryLocation.Finish;
            foreach (var r in rooms)
            {
                var bb = r.get_BoundingBox(null);
                Log(tag + " ROOM id=" + r.Id.IntegerValue + " uniqueId=" + r.UniqueId + " name=" + r.Name + " number=" + r.Number
                    + " area_ft2=" + r.Area.ToString("R") + " perimeter_ft=" + r.Perimeter.ToString("R")
                    + " level=" + (r.Level == null ? "<null>" : r.Level.Name + ":" + r.Level.Id.IntegerValue)
                    + " center_ft=(" + Inv(r.Location as LocationPoint == null ? double.NaN : (r.Location as LocationPoint).Point.X, 1) + ","
                    + Inv(r.Location as LocationPoint == null ? double.NaN : (r.Location as LocationPoint).Point.Y, 1) + ")"
                    + " bbox_ft=[" + (bb == null ? "<null>" : Inv(bb.Min.X, 1) + "," + Inv(bb.Min.Y, 1) + ".." + Inv(bb.Max.X, 1) + "," + Inv(bb.Max.Y, 1)) + "]");
                var loops = r.GetBoundarySegments(opts);
                Log(tag + " ROOM id=" + r.Id.IntegerValue + " loops=" + (loops == null ? -1 : loops.Count));
                if (loops == null) continue;
                for (int i = 0; i < loops.Count; i++)
                {
                    Log(tag + " ROOM id=" + r.Id.IntegerValue + " loop=" + i + " segments=" + loops[i].Count);
                    foreach (var seg in loops[i])
                    {
                        var c = seg.GetCurve();
                        var p0 = c.GetEndPoint(0);
                        var p1 = c.GetEndPoint(1);
                        Log(tag + " ROOM id=" + r.Id.IntegerValue + " loop=" + i + " seg=" + seg.ElementId.IntegerValue
                            + " type=" + c.GetType().Name
                            + " p0_mm=(" + Inv(p0.X, MmPerFoot) + "," + Inv(p0.Y, MmPerFoot) + ") p1_mm=(" + Inv(p1.X, MmPerFoot) + "," + Inv(p1.Y, MmPerFoot) + ")");
                    }
                }
            }
        }

        private static void ExportIfc(Document doc, string stem)
        {
            var ifcPath = Path.Combine(_outDir, stem + ".ifc");
            if (File.Exists(ifcPath)) File.Delete(ifcPath);
            var opt = new IFCExportOptions { FileVersion = IFCVersion.IFC4, ExportBaseQuantities = true };
            opt.AddOption("ExportIFCCommonPropertySets", "true");
            // Whole-model export: no FilterViewId, so rooms are not hidden by a 3D view filter.
            Log("IFC_OPTIONS stem=" + stem + " FileVersion=" + opt.FileVersion + " ExportBaseQuantities=" + opt.ExportBaseQuantities
                + " FilterViewId=" + (opt.FilterViewId == null ? "null" : opt.FilterViewId.IntegerValue.ToString())
                + " option[ExportIFCCommonPropertySets]=true");
            bool exported = false;
            using (var tx = new Transaction(doc, "Export IFC4"))
            {
                tx.Start();
                exported = doc.Export(_outDir, stem, opt);
                var st = tx.Commit();
                Log("EXPORT_TX " + st);
            }
            Log("EXPORTED_IFC " + ifcPath + " ok=" + exported + " exists=" + File.Exists(ifcPath)
                + " size=" + (File.Exists(ifcPath) ? new FileInfo(ifcPath).Length.ToString() : "0"));
            if (!exported) throw new Exception("Revit IFC4 export returned false");
        }
    }
}
