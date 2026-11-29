// The tour card's words for each hands-on step (studio-tour.jsx), written for someone who has never used a 3D tool:
// `act` is the one thing to do now, in one sentence, naming where it is on screen; `see` is what happens when it is
// done, and puts a name to anything new (a shot, the timeline, a rail). A step whose card points at several targets
// in turn (rail, play) says them one at a time, by the target the card is on (`role`).
import { ko } from "./locale.js";
import { ORBIT_KEY, UNDO_KEYS } from "./camera-tutorial-steps.jsx";

const RAIL = {
	"select-shot": {
		act: () => ko(<>Click the middle of the <b>Shot 1</b> block in the timeline.</>, <>타임라인의 <b>Shot 1</b> 블록 가운데를 클릭하세요.</>, <>点击时间线里 <b>Shot 1</b> 块的中间。</>),
		see: () => ko("Next you draw a rail: the path the camera travels along while it films, like a track for a camera cart. Its button appears once the shot is selected.",
			"다음은 레일 그리기입니다. 레일은 카메라가 찍으면서 따라 움직일 길입니다(촬영용 카메라 수레의 선로). 샷을 선택하면 그 버튼이 나타납니다.",
			"接下来画轨道：轨道是摄影机边拍边移动的路线，就像摄影车的轨道。选中镜头后它的按钮会出现。"),
	},
	"draw-rail": {
		act: () => ko(<>Click <b>Draw rail</b> (the ring marks it).</>, <><b>레일 그리기</b>를 누르세요(링으로 표시된 버튼).</>, <>点击 <b>绘制轨道</b>（圆圈标出的按钮）。</>),
		see: () => ko("A rail is the path the camera travels along while it films. The button opens a map of the stage seen from above (the top view), and you draw that path on it.",
			"레일은 카메라가 찍으면서 따라 움직일 길입니다. 버튼을 누르면 무대를 위에서 내려다본 지도(탑뷰)가 열리고, 거기에 그 길을 그립니다.",
			"轨道是摄影机边拍边移动的路线。按下按钮会打开从上往下看舞台的地图（俯视图），在上面画出这条路线。"),
	},
	"top-view": {
		act: () => ko(<>On the map, press and <b>trace the dotted line</b>, then let go.</>, <>지도 위에서 누른 채 <b>점선을 따라 그은 뒤</b> 손을 떼세요.</>, <>在地图上按住，<b>沿虚线画</b>，然后松开。</>),
		see: () => ko("The line you drew becomes the camera's path. The blue dot is the person, the arrow is where they go.",
			"그은 선이 카메라가 지나갈 길이 됩니다. 파란 점은 사람, 화살표는 사람이 가는 방향입니다.",
			"你画的线就是摄影机的路线。蓝点是人物，箭头是人物前进的方向。"),
	},
};

const PLAY = {
	"look-through": {
		act: () => ko(<>First click <b>Look through</b> (eye icon, bottom right).</>, <>먼저 오른쪽 아래의 <b>샷 시점</b>(눈 아이콘)을 누르세요.</>, <>先点击右下角的 <b>镜头视角</b>（眼睛图标）。</>),
		see: () => ko("The big view shows what your camera sees.", "큰 화면이 내 카메라가 보는 그림으로 바뀝니다.", "大画面会显示你的摄影机看到的画面。"),
	},
	"press-play": {
		act: () => ko(<>Now press <b>▶</b> above the timeline.</>, <>이제 타임라인 위의 <b>▶</b>(재생)를 누르세요.</>, <>现在按时间线上方的 <b>▶</b>（播放）。</>),
		see: () => ko("You watch the scene as your camera films it, riding your rail. Watch it to the end.",
			"내 카메라가 레일을 타고 찍은 장면이 재생됩니다. 끝까지 지켜보세요.",
			"会播放你的摄影机沿轨道拍下的画面。请看到结尾。"),
	},
};

// the model chapter, by the target the card is on (studio-tour-steps.jsx CONNECT_TARGETS, PROVIDER_TARGETS); the hosted
// site's install card and the signed-out card keep the step's own text
const CONNECT = {
	menu: {
		act: () => ko(<>Click <b>⋯</b> at the top of the Agent panel (bottom right).</>, <>오른쪽 아래 에이전트 패널 위쪽의 <b>⋯</b>를 누르세요.</>, <>点击右下角智能体面板上方的 <b>⋯</b>。</>),
		see: () => ko("The agent results so far were stored examples. To direct it yourself, you connect the AI you already use (a Claude or ChatGPT account, or an API key). The practice scene was cleared to an empty project.",
			"지금까지 본 에이전트 결과는 미리 만들어 둔 예시였습니다. 직접 시키려면 이미 쓰는 AI(Claude·ChatGPT 계정이나 API 키)를 연결합니다. 연습한 장면은 치우고 빈 프로젝트로 바꿨습니다.",
			"前面看到的智能体结果是预先存好的示例。想自己指挥它，就要连接你已经在用的 AI（Claude、ChatGPT 账号或 API 密钥）。练习用的场景已清空，换成了空项目。"),
	},
	"menu-item": {
		act: () => ko(<>Click <b>Connect a model…</b> in the menu.</>, <>메뉴에서 <b>Connect a model…</b>을 누르세요.</>, <>点击菜单里的 <b>Connect a model…</b>。</>),
		see: () => ko("The list of services you can connect opens.", "연결할 수 있는 서비스 목록이 열립니다.", "会打开可以连接的服务列表。"),
	},
	search: {
		act: () => ko(<>In <b>Search providers</b>, type the service you use (Claude, ChatGPT, Gemini…).</>, <><b>Search providers</b> 칸에 쓰고 있는 서비스 이름(Claude, ChatGPT, Gemini 등)을 쓰세요.</>, <>在 <b>Search providers</b> 框里输入你在用的服务名（Claude、ChatGPT、Gemini 等）。</>),
		see: () => ko("The long list shrinks to that service. You can also do this later: Finish guide ends the guide now.", "긴 목록이 그 서비스만 남습니다. 나중에 해도 됩니다. 가이드 끝내기를 누르면 지금 끝납니다.", "长长的列表只剩那个服务。也可以以后再连：点“结束向导”现在就结束。"),
	},
	"sign-in": {
		act: () => ko(<>Click <b>Sign in with …</b> (ringed). With an API key, paste it into the key field and save.</>, <>링으로 표시된 <b>Sign in with …</b>를 누르세요. API 키가 있으면 키 칸에 붙여 넣고 저장하세요.</>, <>点击圆圈标出的 <b>Sign in with …</b>。有 API 密钥的话，粘贴到密钥框里保存。</>),
		see: () => ko("A browser window opens: log in there, allow access and come back. When the service shows under Connected, the agent is yours. Then press Finish guide.",
			"브라우저 창이 열리면 로그인하고 허용을 누른 뒤 돌아오세요. 서비스가 Connected 아래에 뜨면 연결된 것입니다. 그다음 가이드 끝내기를 누르세요.",
			"浏览器会打开一个窗口：在那里登录、允许，再回到这里。服务出现在 Connected 下就连好了。然后点“结束向导”。"),
	},
	"connect-list": {
		act: () => ko(<>Pick the service you already use in the list.</>, <>목록에서 이미 쓰는 서비스를 고르세요.</>, <>在列表里选你已经在用的服务。</>),
		see: () => ko("A subscription signs in in your browser, an API key is pasted here. Once connected it shows under Connected.", "구독은 브라우저에서 로그인하고, API 키는 여기에 붙여 넣습니다. 연결되면 Connected 아래에 뜹니다.", "订阅在浏览器里登录，API 密钥粘贴在这里。连上后显示在 Connected 下。"),
	},
};
const byRole = (map) => ({ act: ({ role }) => map[role]?.act(), see: ({ role }) => map[role]?.see() });

export const STEP_WORDS = {
	fly: {
		act: () => ko(<>In the big 3D view in the middle, <b>hold the right mouse button and drag</b>.</>, <>가운데 큰 3D 화면에서 <b>마우스 오른쪽 버튼을 누른 채 끌어</b> 보세요.</>, <>在中间的大 3D 画面里<b>按住鼠标右键拖动</b>。</>),
		see: () => ko("The view turns, like turning your head. There is no Next button: each card moves on by itself once you have done it.",
			"고개를 돌리듯 보는 방향이 바뀝니다. 다음 버튼은 없습니다. 해 보면 카드가 저절로 다음으로 넘어갑니다.",
			"视角会像转头一样转动。没有“下一步”按钮：做到了，卡片会自己进入下一步。"),
	},
	walk: {
		act: () => ko(<>Keep the <b>right button held</b> and press each of the six keys in the picture once.</>, <><b>오른쪽 버튼을 누른 채로</b> 그림의 키 여섯 개를 하나씩 눌러 보세요.</>, <><b>保持按住右键</b>，把图里的六个键各按一次。</>),
		see: () => ko("W S move forward and back, A D left and right, Q E down and up. A key in the picture lights up once pressed.",
			"W·S는 앞뒤, A·D는 좌우, Q·E는 아래위로 움직입니다. 누른 키는 그림에서 색이 바뀝니다.",
			"W S 前后，A D 左右，Q E 下上。按过的键在图里会亮起。"),
	},
	dolly: {
		act: () => ko(<>Over the 3D view, <b>roll the mouse wheel</b> (trackpad: two fingers up and down).</>, <>3D 화면 위에서 <b>마우스 휠을 굴려</b> 보세요(트랙패드는 두 손가락으로 위아래).</>, <>在 3D 画面上<b>滚动鼠标滚轮</b>（触控板：两指上下滑）。</>),
		see: () => ko("The view moves closer and farther.", "화면이 가까워지고 멀어집니다.", "画面会拉近、推远。"),
	},
	orbit: {
		act: () => ko(<>Hold <kbd>{ORBIT_KEY}</kbd> and <b>drag with the left button</b>.</>, <><kbd>{ORBIT_KEY}</kbd> 키를 누른 채 <b>마우스 왼쪽 버튼으로 끌어</b> 보세요.</>, <>按住 <kbd>{ORBIT_KEY}</kbd>，<b>用鼠标左键拖动</b>。</>),
		see: () => ko("The view circles around the cube, keeping it in the middle.", "큐브를 가운데 둔 채 그 둘레를 돕니다.", "视角以立方体为中心绕着它转。"),
	},
	pick: {
		act: () => ko(<><b>Click the cube</b> in the outline.</>, <>테두리로 표시된 <b>큐브를 클릭</b>하세요.</>, <><b>点击</b>框出来的<b>立方体</b>。</>),
		see: () => ko("It is selected: it lights up in the list of everything in the scene (the Outliner, left), and its settings open on the right.",
			"큐브가 선택됩니다. 왼쪽의 장면 목록(아웃라이너)에 표시되고, 오른쪽에 큐브 설정이 열립니다.",
			"立方体被选中：左边的场景列表（大纲）里会高亮，右边打开它的设置。"),
	},
	move: {
		act: () => ko(<>Press one of the <b>colored arrows</b> on the cube and drag.</>, <>큐브에 생긴 <b>색깔 화살표</b> 하나를 누른 채 끌어 보세요.</>, <>按住立方体上的一个<b>彩色箭头</b>拖动。</>),
		see: () => ko(<>The cube slides that way. <kbd>{UNDO_KEYS}</kbd> undoes it.</>, <>큐브가 그 화살표 방향으로 움직입니다. 되돌리려면 <kbd>{UNDO_KEYS}</kbd>.</>, <>立方体会朝那个方向移动。<kbd>{UNDO_KEYS}</kbd> 撤销。</>),
	},
	"camera-mode": {
		act: () => ko(<>Click the <b>film camera icon</b> at the top middle of the 3D view (or press <kbd>3</kbd>).</>, <>3D 화면 위쪽 가운데의 <b>영상 카메라 아이콘</b>을 누르세요(키보드 <kbd>3</kbd>).</>, <>点击 3D 画面上方中间的<b>摄像机图标</b>（或按 <kbd>3</kbd>）。</>),
		see: () => ko("The Studio switches to filming. From here on you set up the camera that shoots the scene.", "촬영 화면으로 바뀝니다. 여기서부터는 장면을 찍을 카메라를 세팅합니다.", "切换到拍摄模式。从这里开始布置拍场景的摄影机。"),
	},
	shot: {
		act: () => ko(<>In the timeline at the bottom, click <b>+</b> in the <b>Camera Cuts</b> row.</>, <>아래 타임라인의 <b>카메라 컷</b> 줄에서 <b>+</b>를 누르세요.</>, <>在下方时间线的 <b>摄影机剪辑</b> 行点 <b>+</b>。</>),
		see: () => ko("A shot appears: one camera and the stretch of time it films. The timeline (the bar at the bottom) is the scene's time, left to right.",
			"샷이 하나 생깁니다. 샷은 카메라 하나와 그 카메라가 찍는 시간 구간입니다. 아래 타임라인은 장면의 시간을 왼쪽에서 오른쪽으로 보여 줍니다.",
			"会出现一个镜头：一台摄影机和它拍摄的那段时间。下面的时间线从左到右是场景的时间。"),
	},
	look: {
		act: () => ko(<>Click <b>Look through</b> (eye icon) under the small picture, bottom right.</>, <>오른쪽 아래 작은 화면 밑의 <b>샷 시점</b>(눈 아이콘)을 누르세요.</>, <>点击右下角小画面下方的 <b>镜头视角</b>（眼睛图标）。</>),
		see: () => ko(<>The big view shows what your new camera sees. At the first frame the person may still be indoors: they come out when it plays. <kbd>Esc</kbd> goes back.</>,
			<>큰 화면이 방금 만든 카메라가 보는 그림으로 바뀝니다. 첫 장면이라 사람이 아직 안 보일 수 있습니다. 재생하면 나옵니다. <kbd>Esc</kbd>로 돌아옵니다.</>,
			<>大画面显示新摄影机看到的画面。第一帧人物可能还在屋里，播放时就会出来。按 <kbd>Esc</kbd> 返回。</>),
	},
	lens: {
		act: () => ko(<>Press the <b>mm</b> number (ringed) and drag left or right. Or point at it: <b>&lt; &gt;</b> arrows appear on its sides to click.</>,
			<>링으로 표시된 <b>mm</b> 숫자를 누른 채 좌우로 끌어 보세요. 숫자에 마우스를 올리면 양옆에 <b>&lt; &gt;</b>가 나타나 눌러도 됩니다.</>,
			<>按住圆圈标出的 <b>mm</b> 数字左右拖动。或把鼠标放上去：两边会出现 <b>&lt; &gt;</b> 可以点。</>),
		see: () => ko("That is the lens. A bigger number zooms in, a smaller one shows more. The picture changes right away.", "이 숫자가 렌즈입니다. 크면 당겨 찍히고, 작으면 넓게 찍힙니다. 화면이 바로 바뀝니다.", "这个数字就是镜头焦距。数字大拍得近，数字小拍得广。画面会马上变化。"),
	},
	aspect: {
		act: () => ko(<>Click one of the frame shapes: <b>16:9</b>, <b>9:16</b>, <b>2.39</b>…</>, <>화면 비율 버튼 하나를 누르세요: <b>16:9</b>, <b>9:16</b>, <b>2.39</b>…</>, <>点一个画幅按钮：<b>16:9</b>、<b>9:16</b>、<b>2.39</b>…</>),
		see: () => ko("The shape of the picture changes: 16:9 is a usual video, 9:16 a phone held upright, 2.39 cinema.", "찍히는 화면 모양이 바뀝니다. 16:9는 보통 영상, 9:16은 휴대폰 세로 영상, 2.39는 영화 화면입니다.", "画面形状会变：16:9 是普通视频，9:16 是竖屏手机，2.39 是电影。"),
	},
	length: {
		act: () => ko(<>Grab the shot's <b>right edge (⋮)</b> and drag it to the <b>dashed line</b>.</>, <>샷의 <b>오른쪽 끝(⋮)</b>을 잡고 <b>점선까지</b> 끌어 늘리세요.</>, <>抓住镜头的<b>右端（⋮）</b>，拖到<b>虚线</b>处。</>),
		see: () => ko("A new shot is very short. Stretched to the line, it films the whole motion.", "새 샷은 아주 짧습니다. 점선까지 늘리면 모션 전체를 찍습니다.", "新镜头很短。拉到虚线就能拍下整段动作。"),
	},
	rail: {
		act: ({ role }) => (RAIL[role] ?? RAIL["select-shot"]).act(),
		see: ({ role }) => (RAIL[role] ?? RAIL["select-shot"]).see(),
	},
	refine: {
		act: () => ko(<>Press one of the <b>violet dots</b> on the rail and drag it sideways.</>, <>레일 위 <b>보라색 점</b> 하나를 누른 채 옆으로 끌어 보세요.</>, <>按住轨道上的一个<b>紫色点</b>往旁边拖。</>),
		see: () => ko("The camera's path bends there. Click a dot and drag its up arrow to raise or lower the camera at that point.", "그 지점에서 카메라 길이 휩니다. 점을 클릭한 뒤 위쪽 화살표를 끌면 그 지점의 카메라 높이가 바뀝니다.", "路线会在那里弯曲。点一个点再拖它的向上箭头，可以升降那里的摄影机。"),
	},
	play: {
		act: ({ role }) => (PLAY[role] ?? PLAY["look-through"]).act(),
		see: ({ role }) => (PLAY[role] ?? PLAY["look-through"]).see(),
	},
	connect: byRole(CONNECT),
	providers: byRole(CONNECT),
};
