# Rig display and saved scenes

The editor keeps the 17-joint rig, mesh styles and skin adapters for posing and playing saved scenes. Coordinates are in metres with Y up. The floor is at y = 0.

- [rig17.js](rig17.js) and [rig17.json](rig17.json) describe the joints and the rest pose.
- [looks/index.js](looks/index.js) maps style names to geometry. The optional `?figure=` query changes the displayed skin.
- [studio/figure.js](studio/figure.js) converts saved body sizes so a project keeps its scale. [studio/skin.jsx](studio/skin.jsx) follows the rig bones.
- [Scene authoring](../../scene/README.md) describes custom Three.js subjects and animation. They can use their own geometry and hierarchy.

The [3.3 motion generator notes](https://github.com/HaD0Yun/CozyClay/blob/ea8f5ff4/src/lowvis/README.md) describe the previous architecture.
