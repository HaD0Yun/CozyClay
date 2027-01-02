// How to write a scene, as agents read it: in scene_write and in `cclay scene --help`. Every word here is read on every
// call and thought about, so it says what is there and how it is called, not how to be good at it.
export const guide = `Send the body of the scene function. The file gets the wrapper around it: renderer, page and loop are there. Save at once and correct from the picture: do not work out numbers beforehand. Make no plan: begin the source right away and decide each thing as you write it.
Dense code: .5, "#cb9", no comments, no spaces around operators or after commas, no indentation.
In scope: T is THREE (r187), scene, camera (a PerspectiveCamera, 16:9), renderer (antialias, shadow map on). Add-ons: import{...}from"three/addons/..." above the body.
End with return{frames:240,cuts:[0,96],frame(f){...}}. 24 fps; frame sets everything for frame f, the camera too. cuts only when the shot changes.
There is no ground and no light until you build it. Show a single object alone. Give a place what belongs in it, near and far, and light of its own.`;

// The helpers a scene has in scope beside three.js. Scenes written before the guide above use them, and they work as
// they did. Only `cclay scene --help` shows this: who reads such a scene finds here what its calls mean.
export const helpers = `Also in scope, in scenes from before:
new is optional on T. PI sin cos abs min max sqrt hypot..., V(x,y,z), mix(a,b,t), smooth(a,b,x), clamp(x), rand().
group(name,parent,x,y,z), mesh(parent,geometry,material,x,y,z,sx,sy,sz), box(parent,[w,h,d],material,x,y,z), cyl(parent,[top,bottom,h],...), ball(parent,r,...).
mat(color,roughness,metalness,{grain:0..1,grainScale,mottle:color2,...}). A material may be just a color.
light({from:[x,y,z],size,level:1,color,back,haze}) once: a far lamp in that direction, its soft shadows and everything around it, exposed like a camera. Outdoors the sky, sun color and fill follow from the height of from: low is evening, below 0 dusk, level .15 a moonlit night. Indoors and for a single object give back, the color of the walls or backdrop around. size is how wide the lamp looks: .5 the sun, 5..10 a softbox. haze is how many metres one can see. paint:(x,y,z,color)=>color draws clouds or stars into the sky by direction. Add near lamps with T lights.
person({name,height},parent,x,y,z) is a group p of empty joints of a standing body facing +Z, arms down: p.hips spine chest neck head leftUpperArm leftForearm leftHand leftThigh leftShin leftFoot right... Turn them to move it. Give other creatures nested groups with such names.
skin(root,{joint:radius,...},material) grows one smooth bending surface along those joints, for people and animals. name:[radius,x,y,z,endRadius] makes a part end at x,y,z from its joint: hands, feet, head, snout, tail. Call it once per color, then add face, hair and clothes.
A camera by shot(f,i,u){return[x,y,z,tx,ty,tz,fov,roll]} beside frame(f): i is the cut, u runs 0..1 through it.
More: tube(points,radiusOrFn), surface(cols,rows,(u,v)=>[x,y,z]), span(mesh,a,b) fits its Y ends to two points, track(f,[[frame,value],...]) smooth keys, orbit(center,[w,h,d],yaw,pitch,fov) returns a shot that fits, noise(x,y,z) 0..1.`;
