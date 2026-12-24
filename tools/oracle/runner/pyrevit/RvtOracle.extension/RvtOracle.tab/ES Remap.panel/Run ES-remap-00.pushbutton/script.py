# -*- coding: utf-8 -*-
# pyright: reportMissingImports=false, reportAttributeAccessIssue=false, reportUndefinedVariable=false
"""pyRevit push button: generate the ES-remap-00 fixture family + observations.

The button creates its own fresh project document with
Application.NewProjectDocument(UnitSystem.Metric) — no project template is
used — builds the seed there (creating a Level/WallType from scratch when the
template-less document has none) and closes that document at the end.
Output goes to tools/oracle/out/<revit-version>-<timestamp>/ next to this
extension, or to the folder given in RVT_ORACLE_OUT.

UNTESTED outside Revit — see tools/oracle/runner/pyrevit/README.md.
"""

__title__ = "Run ES-remap-00"
__doc__ = "Build the S_All seed, then run N1-N4, R1/R2, C1/C2, C3a/C4a and write observations."

import os
import time

from pyrevit import forms  # noqa: F401  (pyRevit ships with the host)

from Autodesk.Revit.DB import UnitSystem

import rvt_oracle

uiapp = __revit__  # noqa: F821  (injected by pyRevit)
app = uiapp.Application

out_root = os.environ.get("RVT_ORACLE_OUT")
if not out_root:
    here = os.path.dirname(os.path.abspath(__file__))
    out_root = os.path.normpath(os.path.join(here, "..", "..", "..", "..", "..", "out"))
stamp = "{}-{}".format(app.VersionNumber, time.strftime("%Y%m%d-%H%M%S"))
out_dir = os.path.join(out_root, stamp)

only = os.environ.get("RVT_ORACLE_ONLY")  # e.g. "N1,R1,C1" to run a subset
only = [s.strip() for s in only.split(",")] if only else None

runner = rvt_oracle.Runner(uiapp, out_dir)
doc = app.NewProjectDocument(UnitSystem.Metric)
try:
    runner.run_all(doc, only=only)
finally:
    if doc.IsValidObject:
        doc.Close(False)
forms.alert("ES-remap-00 run finished.\n\n{} observations\n{}".format(len(runner.observations), out_dir))
