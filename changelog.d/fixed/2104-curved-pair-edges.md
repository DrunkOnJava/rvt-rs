- **Two curved faces of a saved-graphics body meet along the edge they share
  (#2104, RE-504).** Where a surface of revolution, a ruled face or a cone
  shares an edge with another curved face, both faces now take the points
  where the two surfaces meet, as two cylinders have since #2107. Vertices
  more than 0.001 ft from the face beside them fall from 2,655 to 400 on the
  measured models. Against Revit's exports no class's count changes, though
  the bodies that move sit up to 0.00016 ft farther from them. A pipe
  meeting an elbow along a circle both faces hold at a fixed parameter is
  not covered yet (386 of those vertices).
