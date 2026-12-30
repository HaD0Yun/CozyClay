// How to write a scene, as agents read it: in scene_write and in `cclay scene --help`. Every word here is read on every
// call and thought about, so it says what is there and how it is called, not how to be good at it.
export const guide = `Send the body of the scene function, unwrapped. Save at once and correct from the picture: do not work out numbers beforehand.
Dense code: .5, "#cb9", no comments, no indentation, no spaces around operators or commas.
In scope: T is THREE, new optional. scene, PI sin cos abs min max sqrt hypot..., V(x,y,z), mix(a,b,t), smooth(a,b,x), clamp(x), rand().
group(name,parent,x,y,z), mesh(parent,geometry,material,x,y,z,sx,sy,sz), box(parent,[w,h,d],material,x,y,z), cyl(parent,[top,bottom,h],...), ball(parent,r,...).
mat(color,roughness,metalness,{grain:0..1,grainScale,mottle:color2,...}). A material may be just a color.
light({from:[x,y,z],size,level:1,color,back,haze}) once: a far lamp in that direction, its soft shadows and all around it. Level 1 shows what faces it in its own color, at any hour and in any room. Outdoors sky, sun color and fill follow from the height of from: low is evening, below 0 dusk, at level .3. Level .15 is a moonlit night. Indoors and for a single object give back, the color of the walls or backdrop around, which alone lights the shade: #808080 is #303030 there with back #777, black with #333. size: how wide the lamp looks, .5 the sun, 5..10 a softbox. haze: metres one can see. paint:(x,y,z,color)=>color draws clouds or stars by direction. Add near lamps with T lights.
person({name,height},parent,x,y,z) is a group p of empty joints, standing, facing +Z, arms down: p.hips spine chest neck head leftUpperArm leftForearm leftHand leftThigh leftShin leftFoot right... Turn them to move it. Give other creatures nested groups with such names.
skin(root,{joint:radius,...},material) grows one smooth bending surface along those joints. name:[radius,x,y,z,endRadius] ends a part at x,y,z from its joint: hands, feet, head, snout, tail. Call it once per color, then add face, hair and clothes.
End with return{frames:240,cuts:[0,96],frame(f){...},shot(f,i,u){return[x,y,z,tx,ty,tz,fov,roll]}}. 24 fps, i is the cut, u runs 0..1 through it.
More: tube(points,radiusOrFn), surface(cols,rows,(u,v)=>[x,y,z]), span(mesh,a,b) fits its Y ends to two points, track(f,[[frame,value],...]) smooth keys, orbit(center,[w,h,d],yaw,pitch,fov) returns a shot that fits, noise(x,y,z) 0..1.
There is no ground until you build it. Show a single object alone. Give a place what belongs in it, near and far, and light of its own.
The user sees the scene: close with a sentence or two on what it lacks or you could not check.`;
