// The live, bus and agent suites share one statically imported app fixture.
// Keeping the runners separate avoids re-importing kernel modules through a
// data URL while WebAssembly initialization is still pending on Node 22.
import assert from 'node:assert/strict';
import { parseSync } from 'rolldown/experimental';
import { loadViewWasm } from '../../src/kernel/view-wasm.js';
import { castRig } from '../../src/kernel/rig-kernel.js';
import * as protocol from '../../src/studio-agent-protocol.js';
import * as context from '../../src/studio-agent-context.js';
import * as commands from '../../src/studio-agent-commands.js';
import { createSceneHistoryStore } from '../../src/document-store.js';
import { createObjectsDomain, createMotionDomain, mountHistoryCast } from './history-owners.mjs';
import { createStageDomain } from '../../src/domains/stage.js';
import { createCharacterEntry, createCharacterLayer, addScene, duplicateScene, renameScene, removeScene, isProxyFigure } from '../../src/scenes.js';
import * as characterKind from '../../src/character-kind.js';
import * as characterNames from '../../src/character-name.js'; import { promptSubjects, PART_COLOURS } from '../../src/kernel/cast-kernel.js';
import { judgeNextWaypoint } from '../../src/kernel/page-math.js';
import { createStableItemId, removeStableItem, updateStableItem } from '../../src/stable-items.js';
import { createCameraBlock, removeCameraRail, updateCameraBlock } from '../../src/camera-block.js';
import { FIGURE, bodyScale, lookBody } from '../../src/lowvis/studio/figure.js';
import { railFollowForNewGeometry } from '../../src/kernel/page-camera.js';
import * as objects from '../../src/kernel/doc-store.js';
import { copyMotionKeys, emptyIkState } from '../../src/kernel/motion-kernel.js';
import { boxBounds, groundHit, lookAngles } from '../../src/kernel/app-math.js';
import { compileTakeSource } from '../../src/domains/motion/take-source.js';
import { skeletonFor } from '../../src/kernel/rig-kernel.js';
import { sampleAt } from '../../src/sample-at.js';
import { createShot, shotAtFrame, addShotAtFrame } from '../../src/kernel/camera-kernel.js';
import { placementAt } from '../../src/kernel/camera-kernel.js';
import * as studioActions from '../../src/studio-actions.js';
import { createCommandBus, withCommandHistory } from '../../src/command-bus.js';
import { createStudioAppBinding } from '../../src/studio-app-binding.js';
import { createAppContext } from '../../src/app-context.js';
import { mountShots } from './shots-hook.mjs';
import { installNodePoseBus } from './pose-kernel-fixture.mjs';
import { createStudioAppActions } from '../../src/commands/index.js';
import { HISTORY_LIMIT } from '../../src/history.js';
import { focalMmToFov, fovToFocalMm, IMAGE_MODELS, CUSTOM_MOVE, SUBJECT_HEIGHT_M, composePrompt, deriveShot } from '../../src/shot.js';
import { objectTransformAt } from '../../src/kernel/page-math.js'; import { createShotSubjectSampler } from '../../src/kernel/camera-cast.js'; import { subjectsCenter } from '../../src/shot-subjects.js';
import { dispatchLiveFrame } from '../../src/live-control.js';
import { studioBusy } from '../../src/studio-busy.js';
import { characterRowId } from '../../src/hierarchy-model.js';
import * as attachKernel from '../../src/kernel/attach-kernel.js';

import { readStudioSource } from './verify-domain-modules.mjs';
const app = readStudioSource();
const parsed = parseSync('App.jsx', app);
assert.deepEqual(parsed.errors, []);
const declarations = new Map();
function visit(value) {
 if (!value || typeof value !== 'object') return;
 if (value.type === 'FunctionDeclaration') declarations.set(value.id.name, app.slice(value.start, value.end));
 for (const [key, child] of Object.entries(value)) if (key !== 'parent') Array.isArray(child) ? child.forEach(visit) : visit(child);
}
visit(parsed.program);
const ref = current => ({ current });
// The page's reads of its rigs and props (src/kernel/measure-kernel.js: measure.bounds, measure.attach, measure.world)
// are the viewport kernel session's (crate cc-measure page.rs over cc-view's scene and cc-pose's rig). The fixture
// opens that session on the viewport module over its own cast and props as they stand when asked, as the page's
// session follows its stores, and asks it.
const viewKernel = await loadViewWasm();
const VIEW_SETUP = {window:[1280,720],dpr:1,canvas:[0,0,1280,720],buffer:[1280,720],mainPane:[0,0,1280,720],frameCount:48};
function viewMeasure(method,params,{characters,objects,stage,frame}){
 const doc={activeSceneId:'scene',scene:{id:'scene',objects,stage:{...stage,characters:characters.map(({sessionMotion,...row})=>row)}}};
 viewKernel.view('view.open',{view:'binding-fixture',setup:VIEW_SETUP,state:{frame,doc}});
 return viewKernel.view(method,{view:'binding-fixture',...params});
}
const aimAt = (p,t) => ({ yaw: Math.atan2(-(t.x-p.x), -(t.z-p.z)), pitch: Math.atan2(t.y-p.y, Math.hypot(t.x-p.x,t.z-p.z)) });
const forwardFrom = (yaw,pitch) => ({x:-Math.sin(yaw)*Math.cos(pitch),y:Math.sin(pitch),z:-Math.cos(yaw)*Math.cos(pitch)});
// A 48-frame compiled take v3 (standing Y Bot) for the active character.
function clip() {
 const sk=skeletonFor('y-bot-tpose'),I=sk.index,P=sk.restWorldPos,ank=P[I.LeftFoot][1];
 const spec={schema:'cozyclay.motion-spec.v1',fps:24,frames:48,keys:[{f:0,set:{root:[0,P[I.Hips][1]-0.01,0],yaw:0,foot_l:[0.09,ank,-0.03],foot_r:[-0.09,ank,0.03]}}]};
 return compileTakeSource({schema:'cozyclay.take.v3',rig:'y-bot-tpose',spec,placement:{position:[0,0,0],yaw:0},scene:{objects:{}}});
}
// options.characters stands in for the cast a reloaded page reads back from its
// saved scene; options.motionStore is the IndexedDB motion store, which outlives
// the page.
function fixture(options={}) {
 const a=createCharacterEntry({id:'actor-a',model:'y-bot-tpose',x:0,z:0}), b=createCharacterEntry({id:'actor-b',model:'y-bot-tpose',x:4,z:0});
 const chars=options.characters??[a,b], rigs={'actor-a':castRig('actor-a','y-bot-tpose'),'actor-b':castRig('actor-b','y-bot-tpose')};
 const actionsRef=ref(null);
 const revision=ref(0), clock=ref(0), lastObject=ref(0), history=ref({past:[],future:[]}), characterRef=ref(chars), buffer=ref({waypoints:[],motion:null}), state=ref(emptyIkState()), layers=ref(new Map());
 const stage={shotAspect:'16:9',cameraPresetId:null,sensorId:'fullFrame',hasCharSheet:false,floor:true,environmentImage:null,environment:'a sunlit modern living room',style:'moody cinematic lighting, 35mm film look',hasEnvSheet:false,keyLight:{x:6,y:9,z:4,intensity:3,warmth:0,color:null},
  lighting:{preset:'studio',sky:null,skyTop:null,ambient:1,hemiSky:'#ffffff',hemiGround:'#5a5d64',fill:1,fog:0,exposure:1,shadowSoftness:0,envLight:0,ao:0,hdr:null,hdrRotation:0,hdrIntensity:1,hdrBackground:true}};
 const live=ref({characters:chars,objects:[],rigs,shots:[],scenes:[{id:'scene',name:'Fixture',objects:[],shotDocument:null,stage:null}],activeCharacterId:a.id,stage,timeline:{currentFrame:0,frameCount:48},filmback:{sensorId:'fullFrame',aspectRatio:16/9},studioSelection:{kind:'character',id:a.id},studioShotId:null,studioView:{mode:'scene',frame:0,playing:false,lookThrough:false,grid:false,autoColor:false}});
 const camera={position:{x:0,y:1.6,z:5},fov:45};
 const values={}, semantic=[], motionStore=options.motionStore??new Map(), motionSet=[];
 let currentBinding;
 const markSemanticEdit=(domain,before,after)=>{if(before!==after)revision.current++;currentBinding?.invalidate?.(domain,before,after);semantic.push(domain);if(domain==='characters'&&Array.isArray(after)){characterRef.current=after;live.current.characters=after;}if(domain==='shots')live.current.shots=after;};
 // A value owner: set publishes, edit publishes and marks the semantic edit against the value it replaced.
 const owner=(initial,publish,domain)=>{let current=initial;const apply=(update,authored)=>{const before=current;current=typeof update==='function'?update(before):update;publish(current);if(authored)markSemanticEdit(domain,before,current);return current;};return {set:update=>apply(update,false),edit:update=>apply(update,true)};};
 const castOwner=owner(chars,v=>{values.characters=v;},'characters');
 const shotsOwner=owner([],v=>{values.shots=v;},'shots');
 const suppressObjectClock=ref(false);
 const store=ref(withCommandHistory(createSceneHistoryStore([], {onObjects(next){if(!suppressObjectClock.current)lastObject.current=++clock.current;values.objects=next;},onCommit(before,after){markSemanticEdit('objects',before,after);}})));
 const noPublish = name => value => {values[name]=typeof value==='function'?value(values[name]??0):value;};
 // The shot the Send-to-AI package describes: two camera keys (A and B) on the
 // shot under the playhead, and the render's reference-frame capture.
 const keyA={pos:{x:0,y:1.6,z:5},yaw:0,pitch:0,fovDeg:40},keyB={pos:{x:0.5,y:1.6,z:3},yaw:0,pitch:0,fovDeg:40};
 const heroShot=createShot('Hero',0,23,[{frame:0,framing:keyA},{frame:23,framing:keyB}]);
 const filmback={sensorId:'fullFrame',aspectRatio:16/9},fromShot=deriveShot(keyA.pos,{x:0,z:0,rot:0},40*Math.PI/180,SUBJECT_HEIGHT_M,filmback);
 const captures=[],clipboard=[];
 const aiScope={IMAGE_MODELS,CUSTOM_MOVE,SUBJECT_HEIGHT_M,composePrompt,deriveShot,PART_COLOURS,filmback,shot:fromShot,subjectsCenter,activeChar:chars[0],
  cameraSubjectsAt:createShotSubjectSampler({characters:chars,objects:[],shots:[heroShot],frameCount:48,fps:24,activeId:a.id,clipOf:()=>null}),
  activeShot:heroShot,activeCamera:{mode:'keys',followCam:null,cameraRail:null,railFollow:null},cameraKeys:heroShot.cameraKeys,
  moveSequence:{fromShot,phrase:'a slow push-in toward the subject'},followTrack:null,subjectTrack:null,fovDeg:40,charA:{x:0,z:0,rot:0},
  // App's prompt cast comes from the real helper; the first fixture character stands in with a description and pose.
  promptSubjects:(cast,fallback)=>promptSubjects(cast.map((c,i)=>i?c:{...c,subject:'a woman in a red coat',pose:{prompt:'arms crossed'}}),fallback),showB:false,poseA:{prompt:'arms crossed'},poseB:null,environment:stage.environment,style:stage.style,
  cameraMove:'Static / locked-off',customMove:'',hasCharSheet:false,hasEnvSheet:false,partColoursEnabled:false,shotAspectKey:'16:9',shotOutput:{label:'16:9',width:1920,height:1080},characters:chars,
  captureFramingPng:framing=>{captures.push(framing);return `data:image/png;base64,${btoa(JSON.stringify(framing.pos))}`;},captureRef:ref(null),bufferToPng:()=>null,
  navigator:{clipboard:{writeText:async text=>{clipboard.push(text);}}}};
 const scope={...attachKernel,FIGURE,createCommandBus,studioBusy,HISTORY_LIMIT,characterRowId,...characterKind,...characterNames,isProxyFigure,placementAt,...protocol,...context,...commands,...objects,copyMotionKeys,boxBounds,groundHit,lookAngles,sampleAt,shotAtFrame,focalMmToFov,fovToFocalMm,objectTransformAt,aimAt,forwardFrom,
 liveStateRef:live,sceneRevisionRef:revision,charactersRef:characterRef,loadedLayerCharRef:ref(a.id),bufferRef:buffer,ikStateRef:state,ikStatesRef:layers,storeRef:store,
 charHistoryRef:history,opClockRef:clock,lastObjectOpRef:lastObject,studioActionGroupRef:ref(null),motionFullRef:ref(new Map()),
 store:store.current,suppressObjectClockRef:suppressObjectClock,studioBindingRef:ref(null),objectDeleteUndo:null,selectedSceneObjectId:null,
 liveWorkspaceIdRef:ref('workspace'),liveWorkspaceHandleRef:ref('handle'),studioDocumentEpochRef:ref('document'),activeSceneIdRef:ref('scene'),studioSceneEpochRef:ref('epoch'),
 look:ref({yaw:0,pitch:0}),shotCamRef:ref(camera),shotCameraPosRef:ref(null),manualCameraOverrideRef:ref(false),frameCountRef:ref(48),tlFrameRef:ref(0),
 physicsOptions:{protectedFrames:[]},bridge:{ok:false},ikBodyDragRef:ref(false),lineDragRef:ref(null),lineDrawRef:ref(null),linePinDragRef:ref(null),autoPhysicsRunRef:ref(null),recRef:ref(null),restoreRef:ref(null),
 committedIkEdits:[],IK_CORRECTION_BLEND_FRAMES:6,tlFps:24,MAX_WAYPOINTS:32,WALK_SPEED_MPS:1.4,clampRootPosition:v=>Math.max(-11,Math.min(11,v)),judgeNextWaypoint,bodyScale,lookBody,createStableItemId,removeStableItem,createCharacterLayer,updateStableItem,createCameraBlock,removeCameraRail,updateCameraBlock,railFollowForNewGeometry,stageRef:ref(null),
 animatedSceneObjects:[],attachFrameRef:ref((characterId,bone,out)=>{const m=scope.measureKernel('measure.attach',{characterId,bone:bone??null});return m?out.fromArray(m):null;}),
 // Stands in for the mounted prop groups: where each prop is drawn right now.
 propWorldRef:ref((id,out)=>{const m=scope.measureKernel('measure.world',{id});return m?out.fromArray(m):null;}),snapshotCast:()=>({}),markSemanticEdit,setCharacters:castOwner.set,editCharacters:castOwner.edit,setShots:shotsOwner.set,editShots:shotsOwner.edit,
 ...studioActions,addShotAtFrame,shots:[],tlFrame:0,tlFrameCount:48,captureCurrentFraming:()=>({pos:{x:0,y:1.6,z:5},yaw:0,pitch:0,fovDeg:40}),trackFeature:()=>{},window:{dispatchEvent:()=>true},
 ko:options.korean?(en,kr)=>kr:en=>en,isKo:Boolean(options.korean),studioActionsRef:actionsRef,TIMELINE_FPS:24,
 // The scene document: App's own scene handlers over the real scenes.js
 // edits; persistence is a no-op and openScene stands in for the React room swap.
 scenesRef:ref(live.current.scenes),addScene,duplicateScene,renameScene,removeScene,track:()=>{},
 // The project events (src/domains/project-telemetry.js) the inlined domains send: no-ops here, as track is.
 noteSceneLoaded:()=>false,noteRedone:()=>{},noteAutosave:()=>{},noteSaveFailed:()=>{},noteImported:()=>{},persistScenes:()=>{},snapshotActiveScene:()=>scope.scenesRef.current,
 openMotionDb:async()=>({close(){}}),getMotion:async(db,id)=>motionStore.get(id.toLowerCase())??null,
 putMotion:async(db,record)=>{motionStore.set(record.motionId.toLowerCase(),record);return record;}};
 for(const name of ['setTlFps','setProjectManifest','setCameraPos','setFovDeg','setCameraPresetId','setWaypoints','setMotion','setCommittedIkEdits','setIkTick','setTlFrameCount','setToast','setActiveCharacterId','setSelectedHierarchyId','setTlFrame','setWorkflowMode','setLookThroughShot','setGridView','setAutoColor','setTlPlaying','setIkMode','setIkFocus','setKeyLight','setEnvironmentImage','setEnvironment','setStyle','setHasEnvSheet','setShotAspectKey','setSensorFormat','setMovePlaying','setPartColoursEnabled','setPartColoursMode','setGuideMode','setWorkspaceLayout','setInsetPos','setResult','setResultOpen','setCopied','setRecordedVideoName'])scope[name]=noPublish(name);
 scope.setToast=value=>{values.setToast=studioActions.resolveStudioToast(value,Boolean(options.korean),scope.ko).uiMessage;};
 // App's render-time choice for the Send-to-AI package (its mode/imageModel state).
 Object.assign(scope,aiScope,{mode:'image',imageModel:'gpt_image_2'});
 scope.setMotion=value=>{noPublish('setMotion')(value);for(const done of motionSet.splice(0))done(value);};
 scope.setScenes=noPublish('setScenes');
 scope.openScene=(scene,nextScenes)=>{scope.scenesRef.current=nextScenes;live.current.scenes=nextScenes;scope.activeSceneIdRef.current=scene.id;scope.studioSceneEpochRef.current=crypto.randomUUID();};
 // The page asks a rig character's bounds, a carried prop's frame and where a prop is drawn of its viewport's kernel
 // session (src/kernel/measure-kernel.js), which answers null where it refuses. A character with no entry in `rigs`
 // has no rig on stage here (a test takes one away), so nothing is measured on it.
 const kernelMeasure=(method,params)=>{const raw=actual.readStudioState();return viewMeasure(method,params,{characters:raw.characters,objects:raw.objects,stage:raw.stage,frame:live.current.timeline.currentFrame??0});};
 scope.measureKernel=(method,params)=>{
  if(method==='measure.attach'&&!rigs[params.characterId])return null;
  if(method==='measure.world'){const o=store.current.objects.find(row=>row.id===params.id);if(o?.attach&&!rigs[o.attach.characterId])return null;}
  if(method==='measure.bounds'){const raw=actual.readStudioState(),original=raw.characters.find(c=>c.id===params.entity.id)??raw.characters.find(c=>c.model===params.entity.model);if(!original||!raw.targets.get(original.id)?.rig)return null;}
  try{return kernelMeasure(method,params);}catch{return null;}
 };
 const names=['publishStudioShots','commitStudioShots','finishStudioHistoryGesture',"canUndoStudioReceipt",'readStudioCamera','readStudioState','publishStudioCamera','publishStudioStage','snapshotStudioDomain','publishStudioCharacters','syncStudioLayerBuffer','stepStudioHistory','undoScene','redoScene','commitStudioDraft','studioBounds','operateStudio','leaveIkMode','sceneObjectWorldMatrix','recordStudioAction','beginStudioAction','publishStudioDomain','isStudioHistoryRetained','addTimelineShot','runStudioAction',
  'choosePartColours','setInsetCollapsed','expandInset','setShotCameraRail','clearShotCameraRail','changeActiveCamera','attachSceneObject','snapshotIkKeys',
  'validateWaypointAt','castMemberOf','readCharacterWaypoints','writeCharacterWaypoints','addCharacterWaypoint','moveCharacterWaypoint','removeCharacterWaypoint','clearCharacterWaypoints',
  'switchSceneDocument','addSceneDocument','duplicateSceneDocument','renameSceneDocument','deleteSceneDocument',
  'selectSceneDocument','createSceneDocumentFromUi','duplicateSceneDocumentFromUi','renameSceneDocumentFromUi','deleteSceneDocumentFromUi',
  'generate','copyPrompt'];
 // The extracted App functions now reach these same fixture-owned cells through the facade.
 scope.appContext=createAppContext({characters:characterRef,state:live,scenes:scope.scenesRef,getBus:()=>scope.studioBindingRef.current.bus,notify:(...args)=>scope.setToast(...args)}).forRender(scope);
 scope.stageDomain=scope;
 scope.scenesDomain=scope;
 scope.shotsDomain=scope;
 scope.castDomain=scope;
 scope.motionDomain=scope;
 scope.objectsDomain=scope;
 const code=names.map(n=>{assert(declarations.has(n),`actual App function ${n}`);return declarations.get(n);}).join('\n');
 const actual=new Function(...Object.keys(scope),code+`\nreturn {${names.join(',')}};`)(...Object.values(scope));
 Object.assign(scope,actual);
 // React re-renders App with the state it committed: these functions close
 // over render-time state, so every commit is a fresh evaluation of them.
 const renderNames=['generate','copyPrompt'];
 const renderState={mode:scope.mode,imageModel:scope.imageModel},committed={...renderState};
 const renderApp=()=>{const s={...scope,...committed,runStudioAction:actual.runStudioAction};s.appContext=scope.appContext.forRender(s);return new Function(...Object.keys(s),renderNames.map(n=>declarations.get(n)).join('\n')+`\nreturn {${renderNames.join(',')}};`)(...Object.values(s));};
 let rendered=renderApp();
 let binding; const stamps=new Map();
 // The editor's own handlers stand behind the registry. Shot creation is the
 // real App handler; object duplication is a stand-in with the same store write.
 const unwired = name => () => { throw new Error(`${name} is not wired in this fixture`); };
 // Stand-ins for the editor's renderer-bound project work (the export
 // pipeline): each records what it was asked and answers what `stand` says.
 const stand={exporting:false,exportResult:{fileName:'cozyclay-hero.mp4',frameCount:24},exports:[],renders:0,
  project:{name:'Heist',hasFile:true,fileAccess:true,gesture:false},granted:true,saveOutcome:{saved:true,name:'Heist',fileName:'Heist.cclayproject'},saves:[],
  imports:[],fetched:[],importError:null,staleCommits:0,captures,clipboard,motionChecks:[],
  captureError:null,falSubmits:[],falSubmitError:null,ingested:[],ingestResult:{frames:120,fps:24,duration:5},waypointMode:false,
  // The editor's prompt-block run: how many blocks it has, and the toasts it
  // shows when it does not start the generation.
  promptBlockCount:0,generationRuns:0,generationToasts:[],
  falFinished:{job:{id:'fal-job-1',status:'done',video:{url:'https://cdn.example.test/fal-act.mp4'},resolution:'480P',width:832,height:480,fps:24,duration:5,resultDuration:5,cost:0.1},dailyRemaining:2}};
 const actionHandlers=ref({
  state:()=>({shots:live.current.shots,objects:store.current.objects,characters:characterRef.current,frame:0,frameCount:48,selectedObjectId:null,activeCharacterId:'actor-a',promptBlockCount:stand.promptBlockCount,generating:false,motionReady:true,
   exporting:stand.exporting,canExportVideo:live.current.shots.length>0,
   scenes:scope.scenesRef.current.map(({id,name})=>({id,name})),activeSceneId:scope.activeSceneIdRef.current,project:{...stand.project},
   aiShot:{mode:committed.mode,imageModel:committed.imageModel}}),
  setAiShotMode:value=>{renderState.mode=value;},setAiImageModel:value=>{renderState.imageModel=value;},generate:()=>rendered.generate(),
  saveProject:async saveAs=>{stand.saves.push(saveAs);return stand.saveOutcome;},
  projectFileGranted:async()=>stand.granted,
  // The live import_asset path: bytes stored, then ONE atomic store entry.
  importAsset:async (args,context)=>{stand.imports.push(args);if(stand.importError)throw new Error(stand.importError);const object=objects.createCutoutObject({assetId:'img-0a1b2c',aspect:1,height:1.8,name:args.name},store.current.objects,{x:1,z:2});context.commit(()=>store.current.applyAtomic(list=>[...list,object]));return {assetId:'img-0a1b2c',objectId:object.id};},
  fetchImportSource:async url=>{stand.fetched.push(url);if(url.includes('missing'))throw new Error('HTTP 404');return 'data:model/gltf-binary;base64,Z2xURg==';},
  exportShotVideo:async options=>{stand.exports.push(options);return stand.exportResult;},
  // The editor answers a scene change once React has rendered the new room.
  // A commit already under way when the action set its state (staleCommits)
  // releases the waiters before that state is rendered.
  afterRender:()=>{stand.renders++;if(stand.staleCommits>0)stand.staleCommits--;else{Object.assign(committed,renderState);rendered=renderApp();}return Promise.resolve();},
  ...Object.fromEntries(['switchSceneDocument','addSceneDocument','duplicateSceneDocument','renameSceneDocument','deleteSceneDocument'].map(name=>[name,(...args)=>actual[name](...args)])),
  addTimelineShot:()=>actual.addTimelineShot(),
  ...Object.fromEntries(['addCharacterWaypoint','moveCharacterWaypoint','removeCharacterWaypoint','clearCharacterWaypoints','attachSceneObject','setShotCameraRail','clearShotCameraRail','choosePartColours','setInsetCollapsed'].map(name=>[name,actual[name]])),
  // the pose commands edit on the page's WASM scene kernel, through the page's own adapters (pose-kernel-fixture.mjs)
  poseBus:(id,args)=>(scope.poseBusPort??=installNodePoseBus(scope.appContext))(id,args),
  setGuideMode:mode=>scope.setGuideMode(mode),
  readView:actual.readStudioState,publishView:actual.operateStudio,
  setWaypointMode:value=>{stand.waypointMode=value;},
  duplicateSelectedSceneObject:id=>{const source=store.current.objects.find(o=>o.id===id);store.current.applyAtomic(list=>[...list,{...source,id:'copy-1',name:'Copy',x:source.x+0.5}]);},
  ...Object.fromEntries(['splitTimelineShot','duplicateTimelineShot','removeTimelineShot','setTimelineShotRange','moveTimelineShot'].map(name=>[name,unwired(name)])),
  runAllPromptBlocks:()=>{stand.generationRuns++;return [...stand.generationToasts];},
 });
 // Shots now exercise the registered owner, not the removed native history.
 scope.appContext.updatePorts({ revision, read: actual.readStudioState, bounds: actual.studioBounds });
 scope.startupScene={shotDocument:{version:4,shots:[],frameCount:48,waypoints:[]}};
 scope.markCraftAction=()=>{};
 const shotDomain=mountShots(scope.appContext);
 scope.shotsDomain=shotDomain;
 // The history under test is the shipped owned history, not retired native
 // snapshots. Explicit seeding helpers also enter that same facade session.
 Object.assign(scope, { startupStage: { ...stage, characters: chars }, startupShotState: {}, rigs,
  rigReportersRef: ref(new Map()), rigWaitersRef: ref(new Map()), promptTextSessionRef: ref(null),
  takeRecipeRef: ref(null), physicsSourceCacheRef: ref(new Map()), actorStageRef: ref(stage),
  setArdyDuration() {}, setArdyPrompt() {}, setActiveWaypointId() {}, setPendingWaypointFrame() {},
  setSelectedPromptId() {}, setWaypointMode() {}, setPosing() {}, setPosingClosing() {},
 });
 const castDomain=mountHistoryCast(scope.appContext, Boolean(options.korean));
 scope.castDomain=castDomain;
 const objectDomain=createObjectsDomain(scope.appContext, []);
 store.current=Object.create(objectDomain.store);
 store.current.applyAtomic=fn=>scope.appContext.recordAction('objects',()=>objectDomain.write(fn),null,true).result;
 scope.store=store.current;
 const stageDomain=createStageDomain(scope.appContext);
 // Existing depth assertions observe the corresponding owned histories.
 Object.defineProperty(history,'current',{get:()=>({past:[...castDomain.documentStore.history().past,...stageDomain.documentStore.history().past],future:[...castDomain.documentStore.history().future,...stageDomain.documentStore.history().future]})});
 const motionDomain=createMotionDomain(scope.appContext, chars);
 scope.motionDomain=motionDomain;
 scope.setCharacters=rows=>castDomain.load(rows);
 scope.editCharacters=rows=>scope.appContext.recordAction('cast',()=>castDomain.write(rows),null,true).result;
 scope.setShots=shots=>shotDomain.load({shots,frameCount:live.current.timeline.frameCount});
 Object.assign(actionHandlers.current,scope.appContext.actionPorts,
  Object.fromEntries(['addCharacterWaypoint','moveCharacterWaypoint','removeCharacterWaypoint','clearCharacterWaypoints'].map(name=>[name,actual[name]])),
  {setWaypointMode:value=>{castDomain.setWaypointMode(value);stand.waypointMode=value;}});
 const registry=createStudioAppActions(actionHandlers.current);actionsRef.current=registry;
 const poses=[{id:'pose-rest',label:'Rest',bones:{}},{id:'pose-wave',label:'Wave',bones:{}}];
 scope.appContext.updatePorts({revision,read:actual.readStudioState,bounds:actual.studioBounds,poses:()=>poses,recordAction:actual.recordStudioAction,beginAction:actual.beginStudioAction});
 const ports={revision,read:actual.readStudioState,bounds:actual.studioBounds,commit:actual.commitStudioDraft,operate:actual.operateStudio,poses:()=>poses,
 ikRevision(id,stamp){const old=stamps.get(id);if(!old||old.stamp!==stamp)stamps.set(id,{stamp,revision:(old?.revision??0)+1});return stamps.get(id).revision;},
 isRetained:actual.isStudioHistoryRetained,
 canUndo:actual.canUndoStudioReceipt,
 undo:()=>actual.stepStudioHistory(false),redo:()=>actual.stepStudioHistory(true),history:redo=>scope.appContext.historyEntry(redo),finishHistoryGesture:actual.finishStudioHistoryGesture,
 // The motion check runs in the viewport's kernel (crate cc-measure physics.rs, tested there); this fixture has no
 // kernel, so the stand-in answers the receipt's shape from the check it is handed.
 verifyTake(check){stand.motionChecks.push(check);const take=check.cast.find(m=>m.character.id===check.characterId)?.motion;if(!take)return {refused:{code:'TARGET_NOT_READY',message:'The character has no installed take.'}};
  const start=check.range?.startFrame??0,end=Math.min(check.range?.endFrameExclusive??take.frames,take.frames);
  return {characterId:check.characterId,id:check.id,status:'unverified',profile:'studio-motion-v1',range:{startFrame:start,endFrameExclusive:end},evaluatedFrames:end-start,physicsRevision:check.physicsRevision,limitations:[],surfaceMeasured:true,maxFloorPenetrationM:0,maxContactSlipM:0,maxContactFloatM:0,unsupportedFrames:0,supportedCollisionFrames:0,continuityRegressed:false,semanticStatus:'unavailable'};},
 capture(){throw new Error('renderer capture requires browser');},actions:()=>registry,recordAction:actual.recordStudioAction,beginAction:actual.beginStudioAction,showRefusal:scope.setToast};
 Object.assign(ports,scope.appContext.ports); ports.canUndo=actual.canUndoStudioReceipt;
 binding=createStudioAppBinding(ports);currentBinding=binding;scope.studioBindingRef.current={stepHistory:actual.stepStudioHistory,get bus(){return binding.bus;}};binding.refresh();
 const host=()=>binding.refresh().host;
 const confirmation=(name,args)=>{
  if(name!=='run_action'||!registry.list().some(a=>a.id===args.action&&a.exposure==='confirm'&&a.available))return {};
  try{return {confirmationToken:binding.bus.confirm(args.action,args.args)};}catch(error){if(error.code==='INVALID_ARGUMENT')return {};throw error;}
 };
 const request=(name,args)=>({name,args,host:host(),commandId:crypto.randomUUID(),expectedRevision:binding.refresh().revision,expectedTargets:[...store.current.objects,...characterRef.current].map(c=>binding.guard(c.id)),...confirmation(name,args)});
 const call=async(name,args)=>{const response=await dispatchLiveFrame(JSON.stringify({type:'cmd',id:crypto.randomUUID(),name,args}),binding.handlers);assert(response.ok, response.error);return response.value;};
 // A React commit of the state the test sets (and the App's own setters left).
 const render=(patch={})=>{Object.assign(renderState,patch);Object.assign(committed,renderState);rendered=renderApp();};
 return {actionHandlers,render,rendered:()=>rendered,renderState,stand,nextMotion:()=>new Promise(resolve=>{const release=motionDomain.documentStore.subscribe(()=>{const take=motionDomain.motionFor(scope.loadedLayerCharRef.current);if(take){release();resolve(take);}});}),motionStore,values,binding,actual,scope,ports,registry,request,call,revision,semantic,live,store,history,characterRef,buffer,rigs,measure:(method,params)=>kernelMeasure(method,params),host,poses,dispose:()=>{binding.dispose();motionDomain.dispose();stageDomain.dispose();objectDomain.dispose();castDomain.dispose();shotDomain.dispose();}};
}

export { fixture as appFixture, clip, app as appSource, parseSync as parseJavaScript };
export const appProgram = parsed.program;
