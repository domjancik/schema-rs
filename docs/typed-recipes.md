# Driving grouped properties

Choose **Drive…** under Block actions in the bundled editor. Pick Position to move all axes together. Pick Position.Y to replace only the vertical motion. Remove that driver to see the original movement again. The whole source keeps running underneath.

## Example

```yaml
name: Sweep
stack:
  Create.Position:
    Position:
      Create.Position.Group.Bounds:
        Group: front
        Coordinates.X:
          Create.Value.LFO: {Period: 4, Type: 0}
    Position.Y:
      Create.Value: {Value: 0.25}
    driver ranges: {Position.Y: [1, 3]}
```

Group Bounds converts normalized XYZ coordinates into a layout position. Here X sweeps across the group and a separate driver pins Y to 1.5 metres after the normal driver latch delay. Empty Group uses the whole layout. A grouped Position or Rotation reads the corresponding bank attribute. A Color reads the first RGBA sample. A component reads the scalar Value. Ranges apply to scalar drivers, including individual components. Components override the whole driver, which overrides the authored base. A missing whole signal reveals the base. Owners evaluate before drivers as in existing projects.

For **Script.Value** or **Script.Pixel**, add a numeric parameter named `gain` under **Parameters…**. Use `gain` directly in Code. The engine stores it as `param.gain`. An example expression is `(0.5 + 0.5 * sin(t * rate)) * gain` with parameters rate and gain. A parameter accepts an ordinary scalar driver and endpoints. Deleting it removes its driver and endpoints. Code remains authored text. Use up to 32 names, each beginning with an ASCII letter and containing up to 40 letters, digits or underscores. Runtime names and reserved words are excluded.

## Client contract

Use the engine catalog for targets and the registry for recipe definitions. Keep the two responses from the same engine version. Refresh them when switching hosts.

| Client | Targets | Recipes |
| --- | --- | --- |
| Rust | scenic::catalog() | recipes::registry(), recipes::instantiate(id) |
| HTTP and browser engine | GET /api/catalog | GET /api/recipes |
| CLI offline or connected | catalog | recipes |
| MCP | schema_catalog | schema_recipes |

Read the active property's `driver_targets[key]` for kind, component keys and ordered suggestion IDs. Apply the block's active mode and static exclusions. For properties matching `parameter_prefix` use `parameter_target`. Match IDs against the version 1 registry's recipes array. Display the supplied title and description. Submit the chosen root as the driver in one revision-checked set_driver command. The engine allocates IDs. Use null to remove it. Recipe insertion creates ordinary editable nodes. Existing projects never depend on future changes to a recipe. Clients can personalize ordering within the supplied suggestions and should keep the full compatible list available.

## Existing projects

Group Center and XYZ load as Group Bounds in Coordinates mode. The old XYZ driver keys become Coordinates.X, Coordinates.Y and Coordinates.Z, including endpoints. Slide and Random use the corresponding Motion settings to preserve their original timing and seed behavior. New movement recipes can instead combine independent sources. ScenicScript stores any hidden authored fallback in `driver bases`. Partial Position Looks translate between Vector and XYZ while preserving the destination form. Use a full Look for a driven position or color.
