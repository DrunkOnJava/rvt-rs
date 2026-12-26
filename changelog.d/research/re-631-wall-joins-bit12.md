- **Bit 12 of a wall's flag word is an end join, read from the wall's own record (RE-631) (#223).** On the 25 pinned
  2024 to 2027 Autodesk samples and Core Interior, 4,805 walls, the bit is set exactly when the wall's
  `VWallDriver.m_controlJoinsSet` has an end joined or the wall is embedded in another wall, and clear on the 65 walls
  another wall meets only along their length. Nothing reads the word yet.
