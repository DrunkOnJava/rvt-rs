- **Pipe accessories, duct accessories and sprinklers are read from their
  element records** (`OST_PipeAccessory`, `OST_DuctAccessory`,
  `OST_Sprinklers`) and written as `IfcFlowController` (accessories) and
  `IfcFireSuppressionTerminal` (sprinklers), with the same RE-21 instance
  rule as the other MEP family categories. A drainage or rainwater model
  whose downpipes, outlets and clamps are pipe-accessory families exported
  nothing before (a scaffold with no building element); such a model now
  exports its accessories, drawn from their saved meshes.
