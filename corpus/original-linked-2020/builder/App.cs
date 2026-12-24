using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.IFC;
using Autodesk.Revit.UI;
using Autodesk.Revit.UI.Events;

namespace RvtLinkedFixture
{
    public class App : IExternalApplication
    {
        private static string _dir;
        private static string _outDir;
        private static string _log;
        private static bool _started;
        private static bool _finishArmed;
        private static bool _finishSkip;
        private static UIControlledApplication _app;

        public Result OnStartup(UIControlledApplication application)
        {
            _app = application;
            _dir = Path.GetDirectoryName(Assembly.GetExecutingAssembly().Location);
            _outDir = Path.Combine(_dir, "run");
            try
            {
                Directory.CreateDirectory(_outDir);
                File.WriteAllText(Path.Combine(_dir, "startup.log"),
                    DateTime.Now.ToString("o") + " startup dir=" + _dir + " clr=" + Environment.Version);
                if (File.Exists(Path.Combine(_outDir, "done.txt")))
                    return Result.Succeeded;
                application.Idling += OnIdling;
                application.Idling += OnIdlingFinish;
            }
            catch (Exception ex)
            {
                try { File.AppendAllText(Path.Combine(_dir, "startup-error.log"), ex.ToString()); } catch { }
            }
            return Result.Succeeded;
        }

        public Result OnShutdown(UIControlledApplication application) => Result.Succeeded;

        private static void OnIdlingFinish(object sender, IdlingEventArgs args)
        {
            if (!_finishArmed) return;
            if (_finishSkip) { _finishSkip = false; return; }
            _finishArmed = false;
            try { Finish(sender as UIApplication); }
            catch (Exception ex)
            {
                try { Log("FATAL_FINISH " + ex); } catch { }
                try { WriteDone("ERROR"); } catch { }
            }
        }

        private static void OnIdling(object sender, IdlingEventArgs args)
        {
            if (_started) return;
            _started = true;
            try { Run(sender as UIApplication); }
            catch (Exception ex)
            {
                try { Log("FATAL " + ex); } catch { }
                try { WriteDone("ERROR"); } catch { }
            }
        }

        private static void Log(string s)
        {
            File.AppendAllText(_log, s + Environment.NewLine, Encoding.UTF8);
        }

        private static void WriteDone(string s)
        {
            File.WriteAllText(Path.Combine(_outDir, "done.txt"), s + Environment.NewLine + DateTime.UtcNow.ToString("o"));
        }

        private static int IdOf(Element e) { return e.Id.IntegerValue; }

        private static string F(double v)
        {
            return v.ToString("R", CultureInfo.InvariantCulture);
        }

        private class WarningSwallower : IFailuresPreprocessor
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
                        else Log("ERROR_SEEN " + sev + " " + txt);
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

        private static Level AddLevel(Document doc, string name, double elevationFeet)
        {
            Level l = Level.Create(doc, elevationFeet);
            l.Name = name;
            Log("LEVEL id=" + IdOf(l) + " name=" + l.Name + " elev_ft=" + F(l.Elevation));
            return l;
        }

        private static Wall AddWall(Document doc, Level level, string mark, double x1, double y1, double x2, double y2)
        {
            Wall w = Wall.Create(doc, Line.CreateBound(new XYZ(x1, y1, 0), new XYZ(x2, y2, 0)), level.Id, false);
            var mp = w.get_Parameter(BuiltInParameter.ALL_MODEL_MARK);
            if (mp != null && !mp.IsReadOnly) mp.Set(mark);
            var hp = w.get_Parameter(BuiltInParameter.WALL_USER_HEIGHT_PARAM);
            if (hp != null && !hp.IsReadOnly) hp.Set(8.0);
            Log("WALL id=" + IdOf(w) + " mark=" + mark + " levelId=" + IdOf(level) + " level=" + level.Name
                + " typeId=" + IdOf(w.WallType) + " typeName=" + w.WallType.Name
                + " from=(" + F(x1) + "," + F(y1) + ") to=(" + F(x2) + "," + F(y2) + ")");
            return w;
        }

        private static void SetActive3D(Document doc, UIDocument uidoc)
        {
            View3D v = new FilteredElementCollector(doc).OfClass(typeof(View3D)).Cast<View3D>()
                .FirstOrDefault(x => !x.IsTemplate && x.ViewType == ViewType.ThreeD);
            if (v == null)
            {
                var vft = new FilteredElementCollector(doc).OfClass(typeof(ViewFamilyType)).Cast<ViewFamilyType>()
                    .FirstOrDefault(x => x.ViewFamily == ViewFamily.ThreeDimensional);
                if (vft != null)
                {
                    using (var tx = new Transaction(doc, "Create fixture 3D view"))
                    {
                        tx.Start();
                        v = View3D.CreateIsometric(doc, vft.Id);
                        AttachFailureHandler(tx);
                        var vr = tx.Commit();
                        Log("ACTIVE3D_CREATED id=" + (v != null ? IdOf(v).ToString() : "null") + " commit=" + vr);
                    }
                }
            }
            if (v != null)
            {
                uidoc.ActiveView = v;
                Log("ACTIVE3D id=" + IdOf(v) + " name=" + v.Name);
            }
            else Log("ACTIVE3D_NONE");
        }

        private static string TransformText(string tag, ElementId instanceId, Transform t)
        {
            return tag + " instance=" + instanceId.IntegerValue
                + " x=(" + F(t.BasisX.X) + "," + F(t.BasisX.Y) + "," + F(t.BasisX.Z) + ")"
                + " y=(" + F(t.BasisY.X) + "," + F(t.BasisY.Y) + "," + F(t.BasisY.Z) + ")"
                + " z=(" + F(t.BasisZ.X) + "," + F(t.BasisZ.Y) + "," + F(t.BasisZ.Z) + ")"
                + " origin=(" + F(t.Origin.X) + "," + F(t.Origin.Y) + "," + F(t.Origin.Z) + ")";
        }

        private static void Run(UIApplication uiApp)
        {
            Directory.CreateDirectory(_outDir);
            _log = Path.Combine(_outDir, "probe.log");
            File.WriteAllText(_log, "", Encoding.UTF8);
            var app = uiApp.Application;
            Log("START revit=" + app.VersionName + " number=" + app.VersionNumber + " build=" + app.VersionBuild
                + " subversion=" + app.SubVersionNumber + " utc=" + DateTime.UtcNow.ToString("o"));

            string linkPath = Path.Combine(_outDir, "linked-wing-2020.rvt");
            string hostPath = Path.Combine(_outDir, "linked-host-2020.rvt");

            // Linked wing: two clearly separated storeys, plus a return wall on level 1.
            Document linkDoc = app.NewProjectDocument(UnitSystem.Metric);
            Log("LINK_NEW title=" + linkDoc.Title + " path=" + linkDoc.PathName);
            Level linkL1, linkL2;
            using (var tx = new Transaction(linkDoc, "Create linked wing"))
            {
                tx.Start();
                linkL1 = AddLevel(linkDoc, "Link Level 1", 0.0);
                linkL2 = AddLevel(linkDoc, "Link Level 2", 6.0);
                AddWall(linkDoc, linkL1, "LINK-A1", 0, 0, 11, 0);
                AddWall(linkDoc, linkL1, "LINK-A2", 8, 0, 8, 6);
                AddWall(linkDoc, linkL2, "LINK-B1", 0, 4, 11, 4);
                AttachFailureHandler(tx);
                var rr = tx.Commit();
                Log("LINK_TX commit=" + rr);
            }
            linkDoc.SaveAs(linkPath, new SaveAsOptions { OverwriteExistingFile = true, Compact = true });
            Log("LINK_SAVED path=" + linkPath + " size=" + new FileInfo(linkPath).Length);
            linkDoc.Close(false);
            Log("LINK_CLOSED");

            // Host: independent walls placed well away from the link's origin.
            Document doc = app.NewProjectDocument(UnitSystem.Metric);
            Log("HOST_NEW title=" + doc.Title + " path=" + doc.PathName);
            using (var tx = new Transaction(doc, "Create host"))
            {
                tx.Start();
                Level hostL1 = AddLevel(doc, "Host Level 1", 0.0);
                Level hostL2 = AddLevel(doc, "Host Level 2", 10.0);
                AddWall(doc, hostL1, "HOST-A", 0, -40, 18, -40);
                AddWall(doc, hostL2, "HOST-B", 2, -34, 22, -34);
                AttachFailureHandler(tx);
                var rr = tx.Commit();
                Log("HOST_TX commit=" + rr);
            }
            doc.SaveAs(hostPath, new SaveAsOptions { OverwriteExistingFile = true, Compact = true });
            Log("HOST_SAVED path=" + hostPath + " size=" + new FileInfo(hostPath).Length);
            doc.Close(false);
            Log("HOST_CLOSED");

            UIDocument uidoc = uiApp.OpenAndActivateDocument(hostPath);
            doc = uidoc.Document;
            Log("HOST_REOPEN path=" + doc.PathName);
            Log("FINISH_ARMED");
            _finishSkip = true;
            _finishArmed = true;
        }

        private static void ExportNativeLinkedFiles(Document doc, string hostFile, IFCExportOptions options)
        {
            var elements = new FilteredElementCollector(doc).OfCategory(BuiltInCategory.OST_RvtLinks)
                .WhereElementIsNotElementType().Cast<Element>().ToList();
            var guids = new Dictionary<ElementId, string>();
            foreach (var e in elements)
            {
                Parameter p = e.get_Parameter(BuiltInParameter.IFC_GUID);
                string g = (p != null && p.HasValue && p.StorageType == StorageType.String) ? p.AsString() : null;
                Log("LINK_IFCGUID id=" + IdOf(e) + " name=" + e.Name + " value=" + (g ?? "<null>"));
                if (!string.IsNullOrEmpty(g)) guids[e.Id] = g;
            }
            Log("NATIVE_LINK_EXPORT_MAP count=" + guids.Count);
            const string uiPath = @"C:\Program Files\Autodesk\Revit 2020\AddIns\IFCExporterUI\IFCExportUI.dll";
            Assembly asm = AppDomain.CurrentDomain.GetAssemblies().FirstOrDefault(a => a.GetName().Name == "IFCExportUI");
            if (asm == null) asm = Assembly.LoadFrom(uiPath);
            Type t = asm.GetType("BIM.IFC.Export.UI.IFCCommandOverrideApplication");
            if (t == null) throw new InvalidOperationException("IFCExportUI class not found");
            MethodInfo m = t.GetMethod("ExportLinkedDocuments", BindingFlags.Public | BindingFlags.Instance);
            if (m == null) throw new InvalidOperationException("ExportLinkedDocuments not found");
            object app = Activator.CreateInstance(t);
            MethodInfo ser = t.GetMethod("SerializeTransform", BindingFlags.Public | BindingFlags.Static);
            Log("NATIVE_LINK_EXPORT_START host=" + hostFile + " links=" + guids.Count);
            foreach (var e in elements)
            {
                try
                {
                    RevitLinkInstance li = e as RevitLinkInstance;
                    if (li == null) continue;
                    Document ld = li.GetLinkDocument();
                    var du = ld.GetUnits().GetFormatOptions((UnitType)0).DisplayUnits;
                    double f = UnitUtils.ConvertFromInternalUnits(1.0, du);
                    Transform st = li.GetTransform();
                    st.Origin *= f;
                    string serialized = ser == null ? "<null>" : (string)ser.Invoke(null, new object[] { st });
                    Log("LINK_SERIALIZED id=" + IdOf(e) + " factor=" + F(f) + " value=" + serialized);
                }
                catch (Exception ex) { Log("LINK_SERIALIZED_WARN id=" + IdOf(e) + " " + ex); }
            }
            m.Invoke(app, new object[] { doc, hostFile, guids, options });
            Log("NATIVE_LINK_EXPORT_DONE");
            foreach (string f in Directory.GetFiles(_outDir, "host-with-links*").OrderBy(x => x))
                Log("NATIVE_LINK_FILE " + Path.GetFileName(f) + " size=" + new FileInfo(f).Length);
        }

        private static void Finish(UIApplication uiApp)
        {
            UIDocument uidoc = uiApp.ActiveUIDocument;
            if (uidoc == null) throw new InvalidOperationException("No active UIDocument in Finish");
            Document doc = uidoc.Document;
            string linkPath = Path.Combine(_outDir, "linked-wing-2020.rvt");
            string hostPath = Path.Combine(_outDir, "linked-host-2020.rvt");
            Log("FINISH_START path=" + doc.PathName + " activeView=" + (uidoc.ActiveView != null ? uidoc.ActiveView.Name : "<null>"));
            try { SetActive3D(doc, uidoc); }
            catch (Exception ex) { Log("ACTIVE3D_WARN " + ex.Message); }

            ElementId linkTypeId;
            using (var tx = new Transaction(doc, "Load linked wing"))
            {
                tx.Start();
                ModelPath mp = ModelPathUtils.ConvertUserVisiblePathToModelPath(linkPath);
                LinkLoadResult lr = RevitLinkType.Create(doc, mp, new RevitLinkOptions(true));
                Log("LINKLOAD type=" + lr.GetType().FullName + " elementId=" + (lr.ElementId != null ? lr.ElementId.IntegerValue.ToString() : "null")
                    + " loadResult=" + lr.LoadResult);
                linkTypeId = lr.ElementId;
                RevitLinkType lt = doc.GetElement(linkTypeId) as RevitLinkType;
                if (lt != null)
                {
                    Log("LINKTYPE id=" + IdOf(lt) + " name=" + lt.Name + " loaded=" + RevitLinkType.IsLoaded(doc, linkTypeId)
                        + " path=" + ModelPathUtils.ConvertModelPathToUserVisiblePath(lt.GetExternalFileReference().GetAbsolutePath()));
                }
                var existingInstances = new FilteredElementCollector(doc).OfClass(typeof(RevitLinkInstance)).Cast<RevitLinkInstance>().ToList();
                Log("LINKINSTANCE_AFTER_CREATETYPE count=" + existingInstances.Count);
                var instA = existingInstances.FirstOrDefault();
                if (instA == null)
                {
                    instA = RevitLinkInstance.Create(doc, linkTypeId, ImportPlacement.Origin);
                    Log("LINKINSTANCE_CREATED id=" + IdOf(instA));
                }
                // First placed copy: rotate 30 degrees about world Z, then translate.
                Line axis = Line.CreateUnbound(XYZ.Zero, XYZ.BasisZ);
                ElementTransformUtils.RotateElement(doc, instA.Id, axis, 30.0 * Math.PI / 180.0);
                ElementTransformUtils.MoveElement(doc, instA.Id, new XYZ(30, 5, 0));
                // Second placed copy: a different angle and a vertical offset.
                var instB = RevitLinkInstance.Create(doc, linkTypeId, ImportPlacement.Origin);
                ElementTransformUtils.RotateElement(doc, instB.Id, axis, -45.0 * Math.PI / 180.0);
                ElementTransformUtils.MoveElement(doc, instB.Id, new XYZ(55, 15, 2));
                Log("LINKINSTANCES_PLACED ids=" + IdOf(instA) + "," + IdOf(instB));
                AttachFailureHandler(tx);
                var rr = tx.Commit();
                Log("LINK_TX commit=" + rr);
            }

            foreach (RevitLinkInstance li in new FilteredElementCollector(doc).OfClass(typeof(RevitLinkInstance)).Cast<RevitLinkInstance>())
            {
                Log(TransformText("LINKINSTANCE_AFTER", li.Id, li.GetTransform()));
                Log(TransformText("LINKINSTANCE_TOTAL", li.Id, li.GetTotalTransform()));
                try
                {
                    Document ld = li.GetLinkDocument();
                    Log("LINKINSTANCE_DOC id=" + IdOf(li) + " path=" + (ld != null ? ld.PathName : "<null>"));
                }
                catch (Exception ex) { Log("LINKINSTANCE_DOC_WARN " + ex.Message); }
            }

            doc.Save();
            Log("HOST_SAVED_WITH_LINKS size=" + new FileInfo(hostPath).Length + " modified=" + doc.IsModified);

            // 1) Host-only export: default linked-file behaviour.
            {
                var opt = new IFCExportOptions { FileVersion = IFCVersion.IFC4 };
                opt.AddOption("StoreIFCGUID", "true");
                string stem = "host-only";
                using (var tx = new Transaction(doc, "Export host-only IFC4"))
                {
                    tx.Start();
                    bool ok = doc.Export(_outDir, stem, opt);
                    AttachFailureHandler(tx);
                    var rr = tx.Commit();
                    Log("EXPORT_HOSTONLY ok=" + ok + " commit=" + rr + " exists=" + File.Exists(Path.Combine(_outDir, stem + ".ifc")));
                }
            }

            // 2) Native oracle with linked files enabled.
            {
                var opt = new IFCExportOptions { FileVersion = IFCVersion.IFC4 };
                opt.AddOption("StoreIFCGUID", "true");
                opt.AddOption("ExportLinkedFiles", "true");
                string stem = "host-with-links";
                using (var tx = new Transaction(doc, "Export linked IFC4"))
                {
                    tx.Start();
                    bool ok = doc.Export(_outDir, stem, opt);
                    AttachFailureHandler(tx);
                    var rr = tx.Commit();
                    string ip = Path.Combine(_outDir, stem + ".ifc");
                    Log("EXPORT_WITHLINKS ok=" + ok + " commit=" + rr + " exists=" + File.Exists(ip)
                        + " size=" + (File.Exists(ip) ? new FileInfo(ip).Length.ToString() : "0"));
                    if (ok)
                    {
                        // The native UI sets ExportingLinks around its linked-document
                        // helper; without it the IFC exporter ignores the supplied
                        // instance transforms and writes only the first document.
                        opt.AddOption("ExportingLinks", true.ToString());
                        try { ExportNativeLinkedFiles(doc, ip, opt); }
                        catch (Exception ex) { Log("NATIVE_LINK_EXPORT_FATAL " + ex); }
                        finally { opt.AddOption("ExportingLinks", false.ToString()); }
                    }
                }
            }

            Log("DONE_OK");
            WriteDone("OK");
        }
    }
}
