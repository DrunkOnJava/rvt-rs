- **Bit 12 of a pipe's, duct's, conduit's, cable tray's or wire's flag word is a join, read from its own connectors (RE-632) (#223).**
  On the 25 pinned 2024 to 2027 Autodesk samples and Core Interior, 24,499 MEP curves, the bit is set exactly when one
  of the curve's `Connector`s names another element in `m_arrRefs`, and a reference to the curve's own system alone
  leaves it clear. Nothing reads the word yet.
