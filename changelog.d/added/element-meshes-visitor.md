- **`rvt::ifc::element_meshes`: a renderer reads the meshes the glTF writer
  draws without building a `.glb`.** `for_each_element_mesh` visits each
  drawn mesh (entity, matrix, triangles, base colour); `build_gltf` now
  draws through it, and its output is unchanged.
