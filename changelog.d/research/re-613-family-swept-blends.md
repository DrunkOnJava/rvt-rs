- **A family's swept blends are rebuilt from their own records (RE-613) (#156).** A `SweptBlendElem`'s two profiles,
  read as a sweep's are, are paired curve by curve at the turn whose curves start nearest each other and moved one into
  the other along a path of one line or one arc. On 26 saves of Autodesk's sample projects and the two 2014 Stertil
  families, all 31 swept blends with a complete saved mesh match it. A profile family's `m_yOffset` is read, for sweeps
  too. Profiles of different curve counts are refused by name, and no export draws a swept blend yet.
