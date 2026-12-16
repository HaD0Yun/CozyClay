# 독립 장면 편집기

신뢰하는 에이전트가 로컬 `scene/content.js` 한 파일을 작성하고 편집기가 저장할 때마다 읽어 화면에 반영합니다.
이 코드는 연결된 브라우저에서 실행하므로 신뢰하는 파일과 에이전트에만 연결하세요.

## 처음 열기

`Node.js` 22.19 이상에서 내려받은 파일이 있는 폴더를 열고 독립 패키지를 설치합니다.

```sh
npm install --global ./cozyclay-scene-3.3.10.tgz
```

새 작업 폴더에서 아래 명령을 실행합니다.

```sh
cclay-scene init
cclay-scene serve
```

[편집기](http://127.0.0.1:5196/scene/)를 엽니다.
기존 파일이 있다면 `init`을 생략합니다.
다른 장면을 열려면 모든 명령에 같은 `--file`과 `--port`를 지정합니다.
경로는 실행 폴더에서 찾고, 브라우저는 각 파일의 편집 내용을 별도로 보관합니다.

전체 패키지에서는 `cclay-scene` 대신 `cclay scene`을 사용합니다.
소스 저장소에서는 `npm ci`와 `npm run build:scene`을 실행한 뒤 `node bin/scene/cli.mjs serve`로 예제 장면을 엽니다.
`npm run pack:scene`은 별도 실행 패키지를 `artifacts/scene/`에 만듭니다.

## 스케치

뷰포트 오른쪽의 **셰이딩**에서 스케치를 선택하면 흰 바탕에 검은 선으로 물체의 윤곽과 이음매를 그립니다.
채색을 오른쪽으로 끌면 물체의 재질색과 무늬가 드러납니다.
선 굵기와 채색은 각각 두 번 눌러 초기화합니다.

이 브라우저에서 선택한 스타일은 카메라 미리보기, 시간축 썸네일, 장면 캡처와 영상 내보내기에 적용합니다.
원본을 선택하면 기존 조명과 재질 표현으로 돌아갑니다.
장면 파일과 뎁스 출력은 바뀌지 않습니다.

파일 → 내보내기 → 뎁스 (mp4)를 누르면 재생 위치와 관계없이 타임라인의 처음부터 끝까지 한 파일로 내보냅니다.
흑백 선화 영상을 저장하려면 스케치에서 채색을 맨 왼쪽으로 옮긴 뒤 영상 (mp4)을 선택합니다.

파일 → 내보내기 → 블러·모자이크 (mp4)는 전체 타임라인을 가로 1280픽셀의 `reference.mp4`로 저장합니다.
각 컷의 첫 프레임부터 모자이크 한 장과 블러 세 장을 반복합니다.

장면 코드에서 반사나 광택을 직접 그릴 때는 재질의 `userData.sketchColor`에 밑색을 지정하면 스케치에서 그 색으로 경계를 찾고 채색합니다.
직접 작성한 셰이더에서 무늬를 유지하려면 `uniforms`에 `cozySketch: { value: false }`를 추가하고 `uniform bool cozySketch`로 채색을 구분합니다.
편집기는 스케치의 색을 그리는 동안만 이 값을 켭니다.

## 외부 에이전트 연결

에이전트가 `scene/content.js` 한 파일을 직접 저장하면 편집기가 작업 과정을 보여 줍니다.
배경, 피사체, 카메라처럼 눈으로 확인할 단계마다 한 번씩 저장하고, 같은 단계의 수정은 한꺼번에 적용합니다.

새 장면에서는 빈 `scene`과 `group`, `mesh`를 받아 일반 Three.js 객체를 만들 수 있습니다.
같은 장면을 다시 열어도 배치가 같도록 무작위 값은 생성 시점에 `rand()`로 한 번씩 뽑아 둡니다.

```js
export default ({ THREE: T, scene, group, mesh, rand }) => {
  const root = group("Rotor");
  const speed = 0.02;
  const blade = new T.BoxGeometry(2, 0.2, 0.1);
  const paint = new T.MeshStandardMaterial({ color: 0xf69242 });
  for (let i = 0; i < 3; i++) mesh(root, blade, paint, 0, 0, i * 0.1).rotation.z = i * Math.PI / 3;
  scene.add(new T.HemisphereLight(0xffffff, 0xaaaaaa, 2 + rand()));
  return {
    cuts: [0, 120],
    frame(f) { root.rotation.z = speed * f; },
    shot(f, i, u) { return [i ? 1 : 0, u, 5 - u, 0, 0, 0, 34]; }
  };
};
```

기본 길이는 초당 24장으로 240프레임입니다.
`cuts`는 0부터 오름차순으로 컷의 시작 프레임을 받으며 이름을 줄 때는 `{start, name}`을 씁니다.
`shot(f, i, u)`는 절대 프레임과 0부터 시작하는 컷 번호, 컷 안의 진행률을 받아 위치 세 값과 시선 목표 세 값을 반환합니다.
뒤에 수직 화각(기본 40도)과 롤(기본 0라디안)을 붙일 수 있습니다.
편집기가 레일을 만들 때 `frame`을 호출하지 않으므로 카메라는 이전 포즈에 의존하지 않고 계산합니다.
기존 `cameraFrame`과 `shot` 중 하나를 선택합니다.

기본 장면에서 상자의 높이와 색을 바꾸고 네 시점의 구도를 확인하려면 아래 명령을 실행합니다.

```sh
cclay-scene read --find shape.position --context 3
printf '%s' '{"edits":[{"find":"shape.position.y = 0.5","replace":"shape.position.y = 0.75"},{"find":"0xced2d8","replace":"0x993311"}]}' | cclay-scene edit --revision "$REVISION" --frames 0,80,138,228 --inspect Cube --out review.jpg
```

위의 `$REVISION`에는 첫 명령으로 읽은 `revision`을 넣습니다.
`edit`는 원본에서 각각 한 곳에만 일치하고 서로 겹치지 않는 항목을 최대 64개까지 함께 바꿉니다.
단일 `{"find":"Cube","replace":"Box"}`도 지원하며 `write`는 전체 모듈을 표준 입력으로 받습니다.
`capture --frame 48 --out frame.jpg`로 한 장만 확인할 수도 있습니다.

편집기를 연 폴더에서 `cclay-scene config`를 실행하면 실제 실행 파일과 장면의 절대 경로를 담은 `MCP` 설정이 나옵니다.
출력의 `mcpServers` 항목을 사용하는 에이전트의 설정에 추가합니다.
기존 설정 파일을 덮어쓰지 마세요.

에이전트가 미리보기 서버까지 시작하게 하려면 별도로 `serve`를 실행하지 않고 `cclay-scene config --serve`로 설정을 만듭니다.
에이전트가 시작되면 [편집기](http://127.0.0.1:5196/scene/)를 엽니다.
`scene_read({find, context})`로 필요한 코드와 버전을 읽고 `scene_edit({revision, edits, frames})`로 편집 결과와 촬영 이미지를 함께 받습니다.
전체 파일을 읽으려면 `find`를 생략합니다.
다음 수정에 응답의 `revision`을 쓰면 이미 아는 코드를 다시 읽을 필요가 없습니다.
`scene_status`는 편집기의 현재 상태를 보여 줍니다.
위치와 구도만 확인할 때는 `scene_status({inspect:["Cube"], frames:[0,120]})` 또는 `cclay-scene status --inspect Cube --frames 0,120`으로 이미지를 그리지 않고 두 시점의 좌표만 받습니다.

`scene_edit`, `scene_write`, `scene_capture`에 `frames`를 주면 재생 위치를 유지한 채 요청 순서대로 최대 8장을 한 이미지에 담습니다.
프레임 번호는 편집기 기준으로 0부터 시작하며 초당 24장입니다.
`inspect`에 최상위 객체의 `name` 또는 편집기 식별자를 최대 8개 넣으면 프레임별 카메라와 물체의 월드 중심·크기·깊이를 `measurements`에 담습니다.
자식의 이름이나 0부터 시작하는 순번을 붙이면 해당 부분만 측정합니다.
바다 예제의 `ship/bow`는 화물선의 선수, `ship/0`은 화물선의 첫 번째 자식입니다.
편집 응답에서는 `preview.sheet.measurements`를 읽습니다.
`screen`의 왼쪽 위가 `[0,0]`, 오른쪽 아래가 `[1,1]`이며 카메라 뒤에 있으면 `null`입니다.
`centerInFrame`은 경계 상자의 중심으로 판정하므로 실제 가림이나 화면 밖으로 잘린 부분은 이미지에서 확인합니다.

편집기를 닫은 동안에도 파일 읽기와 쓰기는 가능하고, 실행 오류 검증과 카메라 캡처에는 열린 편집기가 필요합니다.
저장 후 촬영만 실패하면 `preview.captureError`를 확인하고 `scene_capture`만 다시 요청합니다.
명령줄과 연결 도구는 버전 충돌과 문법 오류가 나면 원본을 보존합니다.
열린 편집기가 새 모듈을 불러오지 못하면 그 사이 다른 저장이 없는 경우 직전 파일을 복원합니다.
외부에서 직접 저장한 파일은 자동으로 되돌리지 않습니다.

## 큰 장면의 작업 시간 줄이기

카메라 움직임을 시간만으로 계산할 수 있으면 반환 객체에서 `frame(f)`는 장면을, `cameraFrame(f, cut)`은 카메라만 갱신하게 분리합니다.
편집기가 레일을 만들 때는 두 번째 함수만 호출하고, 재생과 촬영 때는 순서대로 둘 다 호출합니다.
기존처럼 `frame`에서 모든 것을 갱신해도 됩니다.

장면 생성 함수에서 받는 `geometry(key, factory)`는 같은 파일을 다시 저장할 때 무거운 고정 형상을 재사용합니다.
예를 들어 `geometry("ground:" + n, () => new THREE.PlaneGeometry(50, 50, n, n))`처럼 외부 값은 키에 포함합니다.
키나 생성 함수 코드가 달라지면 새로 만들며, 공유한 형상은 수정하거나 직접 해제하지 않습니다.
프레임마다 정점이 바뀌는 형상은 일반적인 방식으로 만듭니다.

## 질감과 그림자

`build({ THREE, material, contactShadow, shadows })`에서 필요한 함수만 받습니다.
기존 재질과 직접 만든 셰이더도 그대로 쓸 수 있습니다.

```js
const stone = material(0x817a70, { grain: 0.7, grainScale: 2, roughness: 0.9 });
const dust = material(0xc5a287, { soft: true, opacity: 0.4 });
const shade = contactShadow(group, 1.4, 0.6, 0.45);
shade.position.set(x, 0.01, z);
```

`material`은 `THREE.MeshStandardMaterial`의 옵션을 받습니다.
`grain`은 질감 강도(0~1)이며 `grainScale`을 높이면 무늬가 작아집니다.
무늬는 물체의 로컬 좌표를 따라가며 한 장면에서 같은 질감 데이터를 공유합니다.
`soft: true`는 가장자리가 흐려지는 반투명 재질로 먼지나 연기에 적합합니다.

평평한 바닥에서는 `contactShadow(부모, 가로반경, 세로반경, 불투명도)`를 장면 생성 시 한 번 호출합니다.
부모의 로컬 가로·깊이 평면에 놓이며 같은 부모의 그림자는 한 번에 그립니다.
`frame`에서는 반환값의 `position`, `rotation`, `scale`, `opacity`, `visible`만 바꿉니다.
부모가 바닥에 놓인 채 수평으로 움직이면 그림자도 따라갑니다.

빛의 방향과 물체 모양을 반영하려면 물체를 모두 추가한 뒤 `shadows(sun, [actor, building], floor)`를 호출합니다.
장면에 추가한 `THREE.DirectionalLight`와 그림자를 드리울 물체, 그림자를 받을 바닥을 넘기면 카메라에 맞춰 그림자 영역을 조정합니다.
바닥 그림자만으로 충분한 장면에서는 이 추가 렌더링을 생략할 수 있습니다.

## 편집 내용 유지하기

아웃라이너에서 물체나 카메라를 선택하면 해당 도구가 바로 나타납니다.
하단의 `샷 시점`이나 `3`으로 카메라 구도를 확인하고 `Esc`로 편집 시점에 돌아옵니다.

최상위 객체의 고유한 `name`이 편집기에서 저장한 변환과 연결되며, 배경처럼 선택할 필요가 없는 객체에는 `userData.locked`를 지정합니다.
처음 열 때 원본의 객체 목록과 카메라 컷을 가져옵니다.
코드를 고치면 새 객체와 수정하지 않은 구도를 갱신하고, 사람이 편집한 위치·포즈 키·레일을 유지합니다.
기존 컷의 타이밍을 수정했다면 원본의 새 컷 배치보다 직접 편집한 배치를 우선합니다.
기존 저장본에서는 원본과 일치하는 카메라 이동만 레일로 바꾸고, 직접 수정한 컷과 지운 레일은 그대로 둡니다.

장면 코드에서 카메라를 움직이고 `cuts[].keys`에 주요 프레임 번호를 넣으면 편집기가 구도와 줌을 유지하면서 레일을 만듭니다.
프레임을 생략하면 컷을 8등분해 움직임을 읽으며, 수평 이동이 없거나 10프레임보다 짧은 컷은 키로 편집합니다.
카메라 패널에서 `Edit rail`을 누른 뒤 화면의 점을 끌어 경로를 바꾸거나 시간축의 점을 위아래로 끌어 높이를 바꿉니다.
다른 컷의 점을 눌러도 바로 그 점의 높이를 수정할 수 있고, 그래프 왼쪽에서 높이와 속도를 전환합니다.
컷 설정의 `Restore camera keys`를 누르면 원본에서 가져온 레일을 카메라 키로 되돌립니다.

장면 함수가 받는 `label(en, ko, zh)`로 제목과 객체·컷의 기본 이름을 지정하면 편집기 언어에 맞춰 표시합니다.
일반 문자열과 사용자가 바꾼 이름은 그대로 두고, 객체의 `name`에는 언어에 관계없이 같은 식별자를 씁니다.

이 편집기는 `src/scene-node/SceneEditor.jsx`에서 시작합니다.
수동 역운동학과 포즈 키, 카메라 레일은 편집기에서 직접 다루고, 에이전트와 모션 생성기, 자동 포즈 모델은 포함하지 않습니다.
