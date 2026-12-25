// Makes two-grounds-2024.rvt and two-grounds-2026.rvt: the part of our add-in that builds the project. It ran in
// Revit 2024 (24.3.60.12) and Revit 2026 (26.5.0.14) in Autodesk's cloud (Automation API), and README.md says how
// the project was exported.
using System.Collections.Generic;
using System.Linq;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Architecture;

static class TwoGrounds
{
    static void Do(Document project, string name, System.Action action)
    {
        using (var transaction = new Transaction(project, name))
        {
            transaction.Start();
            action();
            transaction.Commit();
        }
    }

    // A square of 100 ft with a point every 25 ft, flat or with hills.
    static ElementId Surface(Document project, double x, bool hills)
    {
        ElementId id = ElementId.InvalidElementId;
        Do(project, "a ground", () =>
        {
            var points = new List<XYZ>();
            for (int i = 0; i <= 4; i++)
                for (int j = 0; j <= 4; j++)
                    points.Add(new XYZ(x + 25 * i, 25 * j, hills ? (i * j) % 5 : 0));
            id = TopographySurface.Create(project, points).Id;
        });
        return id;
    }

    static CurveLoop Square(double x, double y, double side)
    {
        var corners = new[] { new XYZ(x, y, 0), new XYZ(x + side, y, 0), new XYZ(x + side, y + side, 0), new XYZ(x, y + side, 0) };
        return CurveLoop.Create(corners.Select((corner, i) => (Curve)Line.CreateBound(corner, corners[(i + 1) % 4])).ToList());
    }

    public static Document Make(Application app)
    {
        Document project = app.NewProjectDocument(UnitSystem.Metric);
        Level level = new FilteredElementCollector(project).OfClass(typeof(Level)).Cast<Level>().First();
        Surface(project, 0, false);
        ElementId hills = Surface(project, 200, true);
        Do(project, "a sub-region", () => SiteSubRegion.Create(project, new List<CurveLoop> { Square(220, 20, 40) }, hills));
        Do(project, "a building pad", () =>
        {
            ElementId type = new FilteredElementCollector(project).OfClass(typeof(BuildingPadType)).FirstElementId();
            BuildingPad pad = BuildingPad.Create(project, type, level.Id, new List<CurveLoop> { Square(20, 20, 40) });
            pad.get_Parameter(BuiltInParameter.BUILDINGPAD_HEIGHTABOVELEVEL_PARAM).Set(-3.0);
        });
        return project;
    }
}
