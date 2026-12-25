// Makes stairs-that-repeat.rvt: the part of our add-in that builds the project. It ran in Revit 2024
// (24.3.60.12) in Autodesk's cloud (Automation API), and README.md says how the project was exported.
using System.Collections.Generic;
using System.Linq;
using Autodesk.Revit.ApplicationServices;
using Autodesk.Revit.DB;
using Autodesk.Revit.DB.Architecture;

static class RepeatedStairs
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

    sealed class NoWarnings : IFailuresPreprocessor
    {
        public FailureProcessingResult PreprocessFailures(FailuresAccessor failures)
        {
            failures.DeleteAllWarnings();
            return FailureProcessingResult.Continue;
        }
    }

    // Revit gives a stair made this way its railings by itself.
    static Stairs Stair(Document project, Level bottom, Level top, double y)
    {
        ElementId id;
        using (var scope = new StairsEditScope(project, "a stair"))
        {
            id = scope.Start(bottom.Id, top.Id);
            Do(project, "its run", () =>
            {
                var stairs = (Stairs)project.GetElement(id);
                double length = (stairs.DesiredRisersNumber - 1) * stairs.ActualTreadDepth;
                StairsRun.CreateStraightRun(project, id,
                    Line.CreateBound(new XYZ(0, y, bottom.Elevation), new XYZ(length, y, bottom.Elevation)),
                    StairsRunJustification.Center);
            });
            scope.Commit(new NoWarnings());
        }
        return (Stairs)project.GetElement(id);
    }

    public static Document Make(Application app)
    {
        Document project = app.NewProjectDocument(UnitSystem.Metric);
        Level ground = new FilteredElementCollector(project).OfClass(typeof(Level)).Cast<Level>().First();
        var at = new Dictionary<double, Level> { { 0.0, ground } };
        // Out of order on purpose: Revit numbers the copies by their Levels' ElementIds, not their heights.
        Do(project, "levels", () =>
        {
            foreach (double height in new[] { 10.0, 40.0, 20.0, 50.0, 30.0, 65.0 })
            {
                at[height] = Level.Create(project, height);
                at[height].Name = "At " + height;
            }
        });
        // One stair repeats above itself, the other below itself too. Revit joins only the storeys that are as
        // high as the first: 50 is followed by one of 15 ft, so there it makes a stair of its own.
        var stairs = new[] { Stair(project, ground, at[10], 0), Stair(project, at[20], at[30], 20) };
        var wanted = new[] { new[] { 20.0, 30.0, 40.0, 50.0, 65.0 }, new[] { 10.0, 40.0, 50.0 } };
        for (int i = 0; i < stairs.Length; i++)
            Do(project, "repeat it", () =>
            {
                MultistoryStairs many = MultistoryStairs.Create(stairs[i]);
                foreach (double height in wanted[i])
                {
                    try { many.ConnectLevels(new HashSet<ElementId> { at[height].Id }); }
                    catch (System.Exception) { /* Revit can't join this Level. */ }
                }
            });
        return project;
    }
}
