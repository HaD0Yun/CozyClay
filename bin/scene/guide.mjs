// How to write a scene, as agents read it: in scene_write and in `cclay scene --help`. Every word here is read on every
// call and thought about, so it says what is there and how it is called, not how to be good at it.
export const guide = `Send the body of the scene function. The file gets the wrapper around it: renderer, page and loop are there. Save at once and correct from the picture: do not work out numbers beforehand. Make no plan: begin the source right away and decide each thing as you write it.
Dense code: .5, "#cb9", no comments, no spaces around operators or after commas, no indentation.
In scope: T is THREE (r187), scene, camera (a PerspectiveCamera, 16:9), renderer (antialias, shadow map on). Add-ons: import{...}from"three/addons/..." above the body.
End with return{frames:240,cuts:[0,96],frame(f){...}}. 24 fps; frame sets everything for frame f, the camera too. cuts only when the shot changes.
There is no ground and no light until you build it. Show a single object alone. Give a place what belongs in it, near and far, and light of its own.`;
