// This is a trusted local Three.js scene. Stable names keep hand edits across revisions.
export default function ocean({ THREE: T, renderer, label = en => en, geometry = (_, build) => build() }) {
	const S = new T.Scene(),
		C = new T.PerspectiveCamera(38, 16 / 9, 0.1, 400),
		V = (...a) => new T.Vector3(...a),
		pi = Math.PI,
		{ sin, cos, pow, max, min, abs } = Math;
	let seed = 457;
	function r() {
		seed = (seed * 16807) % 2147483647;
		return seed / 2147483647;
	}
	function sat(x) {
		return min(1, max(0, x));
	}
	function sm(a, b, x) {
		let u = sat((x - a) / (b - a));
		return u * u * (3 - 2 * u);
	}
	function group(p = S) {
		let o = new T.Group();
		p.add(o);
		return o;
	}
	function mesh(p, g, m, x = 0, y = 0, z = 0) {
		let o = new T.Mesh(g, m);
		p.add(o);
		o.position.set(x, y, z);
		return o;
	}
	function mat(color, metalness = 0.18, roughness = 0.47) {
		return new T.MeshStandardMaterial({ color, metalness, roughness, side: T.DoubleSide });
	}
	function lit(color) {
		return new T.MeshBasicMaterial({ color });
	}
	let cube = new T.BoxGeometry(),
		ball = new T.SphereGeometry(1, 32, 20);
	function box(p, m, x, y, z, a, b, c) {
		let o = mesh(p, cube, m, x, y, z);
		o.scale.set(a, b, c);
		return o;
	}
	function ell(p, m, x, y, z, a, b, c) {
		let o = mesh(p, ball, m, x, y, z);
		o.scale.set(a, b, c);
		return o;
	}
	function tube(p, m, pts, rad, n = 10) {
		let path = new T.CatmullRomCurve3(pts.map((a) => V(...a)));
		return mesh(p, new T.TubeGeometry(path, pts.length * 4, rad, n, false), m);
	}
	function surf(p, m, N, M, fn) {
		let g = new T.BufferGeometry(),
			A = [],
			I = [];
		for (let i = 0; i <= N; i++)
			for (let j = 0; j <= M; j++) {
				A.push(...fn(i / N, j / M));
				if (i * j) {
					let k = i * (M + 1) + j;
					I.push(k - M - 2, k - 1, k, k - M - 2, k, k - M - 1);
				}
			}
		g.setAttribute("position", new T.Float32BufferAttribute(A, 3));
		g.setIndex(I);
		g.computeVertexNormals();
		return mesh(p, g, m);
	}
	function flesh(p, m, P, R, flat = 1) {
		let path = new T.CatmullRomCurve3(P.map((a) => V(...a))),
			N = P.length * 7,
			F = path.computeFrenetFrames(N, false);
		return surf(p, m, N, 20, (u, v) => {
			let i = Math.round(u * N),
				h = u * (R.length - 1),
				k = min(R.length - 2, Math.floor(h)),
				a = R[k] + (R[k + 1] - R[k]) * (h - k);
			return path
				.getPointAt(u)
				.addScaledVector(F.normals[i], a * cos(2 * pi * v))
				.addScaledVector(F.binormals[i], a * flat * sin(2 * pi * v))
				.toArray();
		});
	}
	renderer.toneMapping = T.ACESFilmicToneMapping;
	renderer.toneMappingExposure = 1.12;
	S.fog = new T.FogExp2(0xe19680, 0.009);
	let H = new T.HemisphereLight(0xc1ddff, 0x6182a0, 1.45);
	S.add(H);
	function sun(c, i, ...a) {
		let o = new T.DirectionalLight(c, i);
		o.position.set(...a);
		S.add(o);
	}
	sun(0xff9654, 5, -6, 6, -9);
	sun(0xffddbc, 1.65, -5, 8, 6);
	sun(0x86dcff, 2, 7, 4, -3);
	let U = { time: { value: 0 }, hit: { value: 0 }, rise: { value: 0 }, cozySketch: { value: false } };
	const gl = `uniform float time,hit,rise;uniform bool cozySketch;varying vec3 wp;
float hash(vec2 p){vec3 p3=fract(p.xyx*.1031);p3+=dot(p3,p3.yzx+33.33);return fract((p3.x+p3.y)*p3.z);}float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);}float fb(vec2 p){return noise(p)*.55+noise(p*2.13)*.26+noise(p*4.31)*.13+noise(p*9.2)*.06;}
vec3 sky(vec3 d){float y=max(0.,d.y);float l=distance(d,normalize(vec3(-.44,.095,-1.)));vec3 sunset=vec3(1.25,.295,.108);
if(cozySketch)return mix(sunset,vec3(12.),1.-smoothstep(.042,.044,l));
vec3 col=mix(sunset,vec3(.165,.095,.21),smoothstep(0.,.245,y));col=mix(col,vec3(.028,.083,.18),smoothstep(.16,.65,y));vec2 p=d.xz/(y+.035)*vec2(2.,5.);float n=fb(p+time*.028);col=mix(col,vec3(.115,.092,.18)+vec3(.86,.32,.13)*pow(1.-min(1.,y*2.),3.),smoothstep(.41,.66,n)*smoothstep(.01,.16,y));return col+vec3(1.,.46,.12)*(.057/(l+.04)+12.*(1.-smoothstep(.042,.044,l)));}`;
	let end = `
#include <tonemapping_fragment>
#include <colorspace_fragment>
}`;
	const sky = mesh(
		S,
		new T.SphereGeometry(250, 48, 32),
		new T.ShaderMaterial({
			uniforms: U,
			side: T.BackSide,
			vertexShader: `varying vec3 wp;void main(){wp=position;gl_Position=projectionMatrix*viewMatrix*vec4(wp,1.);}`,
			fragmentShader: gl + `void main(){gl_FragColor=vec4(sky(normalize(wp-cameraPosition)),1.);` + end,
		}),
	);
	let waves = `float sea(vec2 p){float t=time;float d=length(p);return .22*sin(dot(p,vec2(.54,.72))+t*1.6)+.16*sin(dot(p,vec2(-.81,.41))+t*1.32)+.09*sin(p.y*1.75+p.x*.45+t*2.)+.29*(fb(p*.65+t*.42)-.5)+hit*.85*sin(d*2.4-6.*t)*exp(-d*.12);}`;
	const water = geometry("ocean", () => {
		const grid = new T.PlaneGeometry(1, 1, 460, 380);
		const ap = grid.attributes.position;
		for (let i = 0; i < ap.count; i++) {
			const x = ap.getX(i) * 2, z = ap.getY(i) * 2;
			ap.setXYZ(i, x * (30 + 115 * x ** 4), 0, z * (24 + 126 * z ** 4));
		}
		return grid;
	});
	let oc = mesh(
		S,
		water,
		new T.ShaderMaterial({
			uniforms: U,
			side: T.DoubleSide,
			vertexShader: gl + waves + `void main(){wp=position;wp.y=sea(wp.xz);gl_Position=projectionMatrix*viewMatrix*vec4(wp,1.);}`,
			fragmentShader:
				gl +
				waves +
				`float h(vec2 p){return sea(p)+.045*fb(p*vec2(3,7)-time)+.009*noise(p*21.+time*2.);}
void main(){vec2 p=wp.xz;vec3 e=normalize(cameraPosition-wp);vec2 q=vec2(.046,0.);vec3 n=normalize(vec3(h(p-q)-h(p+q),.092,h(p-q.yx)-h(p+q.yx)));vec3 d=reflect(-e,n);float fr=.045+.8*pow(1.-max(0.,dot(n,e)),4.);vec3 deep=vec3(.006,.038,.06);vec3 col=mix(deep+vec3(.009,.065,.085)*(wp.y+.45),sky(d)*.52,fr*.83);float a=abs(p.x-time*.42+2.2);float wake=abs(abs(p.y)-2.-max(0.,-p.x)*.042);float fo=fb(p*2.3+time*.8);float foam=max(exp(-wake*1.6)*(1.-smoothstep(9.,14.,a)),max(hit*exp(-length(p)*.18),rise*exp(-abs(length(p-vec2(0,-5))-3.)*.7)));vec3 froth=vec3(.73,.93,1.);float crest=fo+foam*.53+max(0.,wp.y)*.23;col=mix(col,froth,smoothstep(.735,1.,crest));float sh=(1.-smoothstep(9.,13.,a))*(1.-smoothstep(1.,5.,abs(p.y)));col*=1.-.6*sh;col=mix(col,vec3(.92,.34,.215),smoothstep(33.,127.,length(p)));
if(cozySketch){
  vec3 fill=deep*(1.85+.85*smoothstep(.155,.175,wp.y));
  col=mix(fill,froth,smoothstep(.815,.845,crest));
}
gl_FragColor=vec4(col,1.);` +
				end,
		}),
	);
	oc.frustumCulled = false;
	let red = mat(0xb41e17),
		rust = mat(0x631414),
		rail = mat(0xe3c4a2),
		dark = mat(0x1a2430),
		deck = mat(0x593534),
		lamp = lit(new T.Color(5, 2.25, 0.52)),
		windowM = lit(new T.Color(2.5, 1.1, 0.31)),
		cargo = [0xbd4123, 0x20546b, 0xb57933, 0x486a70, 0x922825].map((c) => mat(c));
	let ship = group(),
		parts = [],
		torn = [],
		falling = [];
	function light(p, x, y, z, intensity = 3) {
		let o = new T.PointLight(0xff9331, intensity, 3.6);
		p.add(o);
		o.position.set(x, y, z);
		ell(p, lamp, x, y, z, 0.075, 0.075, 0.075);
	}
	function crate(p, x, y, z, m) {
		box(p, m, x, y, z, 1.84, 0.87, 1.09);
		for (let j of [-1, 1]) {
			for (let i = -5; i <= 5; i++) box(p, m, x + i * 0.162, y, z + j * 0.55, 0.055, 0.8, 0.045);
			for (let k of [-1, 1]) box(p, dark, x, y + k * 0.415, z + j * 0.55, 1.83, 0.036, 0.045);
		}
	}
	for (let s of [-1, 1]) {
		let p = group(ship);
		parts.push(p);
		let rows = [
			[-1.55, 0.85, 0],
			[-1.15, 1.55, 0],
			[0.2, 1.91, 0],
			[1.9, 2, 0],
			[2.48, 2.04, 0],
		];
		function hull(u, v) {
			let i = Math.round(v * 4),
				[y, w] = rows[i],
				b = Math.abs(u * 2 - 1),
				x = b * 11.7,
				z = (u < 0.5 ? -1 : 1) * w * (1 - (s > 0 ? 0.999 : 0.43) * pow(b, s > 0 ? 5 : 10));
			return [s * (x - (s > 0 ? 1.65 : 0.65) * (1 - v) * b ** 5), y + 0.5 * b ** 6, z];
		}
		for (let j = 0; j < 4; j++) for (let k of [-1, 1]) surf(p, j < 2 ? rust : red, 40, 1, (u, v) => hull(0.5 + k * (0.000001 + 0.499999 * u), (j + v) / 4));
		surf(p, deck, 40, 1, (u, v) => hull(0.5 + (v - 0.5) * u, 1));
		box(p, dark, s * 0.04, 0.8, 0, 0.08, 3.3, 3.85);
		for (let i = 0; i < 26; i++) {
			let o = box(p, i % 2 ? dark : red, -s * r() * 0.4, r() * 3 - 0.6, r() * 3.7 - 1.85, r() * 1.3, 0.15 + r() * 0.23, 0.15 + r() * 0.35);
			torn.push(o);
			o.rotation.z = r() - 0.5;
		}
		for (let side of [-1, 1]) {
			let pts = [];
			for (let i = 0; i <= 24; i++) {
				let [x, y, z] = hull(0.5 + (side * 0.5 * i) / 24, 1);
				pts.push([x, y, z]);
				box(p, rail, x, y + 0.19, z, 0.027, 0.4, 0.027);
				if (i % 5 === 2) light(p, x, y + 0.4, z, 1.2);
				if (i % 2 && i < 22) ell(p, dark, x, y - 0.48, z, 0.12, 0.095, 0.045);
			}
			for (let h of [0.02, 0.23, 0.4])
				tube(
					p,
					h === 0.02 ? rust : rail,
					pts.map(([x, y, z]) => [x, y + h, z]),
					h === 0.02 ? 0.075 : 0.022,
					5,
				);
		}
		if (s === -1) {
			box(p, red, -11.35, 1.1, 0, 0.55, 3.45, 2.36);
			for (let i = 0; i < 4; i++) {
				let y = 2.91 + i * 0.7,
					w = i === 3 ? 4.35 : 3.35;
				box(p, rail, -8.67, y, 0, 2.43, 0.72, w);
				box(p, dark, -8.67, y + 0.36, 0, 2.68, 0.09, w + 0.15);
				for (let j = -3; j <= 3; j++) {
					for (let k of [-1, 1]) {
						box(p, (i + j) % 3 ? windowM : dark, -8.67 + j * 0.32, y + 0.07, k * w * 0.501, 0.235, 0.245, 0.04);
						box(p, j % 3 ? windowM : dark, -8.67 + k * 1.22, y + 0.07, j * 0.42, 0.035, 0.24, 0.29);
					}
				}
			}
			box(p, rust, -10.5, 3.9, 0, 0.85, 2.5, 1.6);
			box(p, dark, -10.5, 5.3, 0, 0.87, 0.44, 1.65);
			box(p, rail, -8.4, 6.32, 0, 0.09, 1.98, 0.09);
			for (let i = 0; i < 3; i++) box(p, rail, -8.4, 5.85 + i * 0.5, 0, 0.09, 0.069, 1.84 - i * 0.52);
			light(p, -8.4, 7.33, 0);
		} else {
			box(p, rail, 10, 3.76, 0, 0.088, 2.2, 0.088);
			light(p, 10, 4.89, 0);
			tube(
				p,
				dark,
				[
					[8.6, 2.7, 0],
					[10, 4.7, 0],
					[11.6, 3, 0],
				],
				0.018,
			);
		}
		for (let i = 0; i < (s > 0 ? 4 : 3); i++)
			for (let j = -1; j <= 1; j++) {
				let n = i === 3 ? 1 : 1 + Math.floor(r() * 2);
				if (i === 0) n = 1;
				if (i === 3 && j) continue;
				for (let k = 0; k < n; k++) {
					let unit = group(p);
					unit.position.set(s * (2.32 + i * 1.92), 2.96 + k * 0.9, j * 1.16);
					crate(unit, 0, 0, 0, cargo[Math.floor(r() * 5)]);
					if (i === 0 || (i === 1 && k === 1)) falling.push([unit, unit.position.clone(), s, j, i]);
				}
			}
	}
	let beast = group(),
		skin = mat(0x15505a, 0.31, 0.31),
		belly = mat(0x458688, 0.3, 0.35),
		ridge = mat(0x112e40, 0.34, 0.3),
		fin = mat(0x287782, 0.26, 0.34),
		black = mat(0x071320),
		eye = lit(new T.Color(4, 0.82, 0.012)),
		spark = lit(new T.Color(0.17, 1.36, 1.35));
	for (let m of [skin, belly, ridge, fin])
		m.onBeforeCompile = (sh) => {
			sh.vertexShader = "varying vec3 texP;\n" + sh.vertexShader.replace("#include <begin_vertex>", "#include <begin_vertex>\ntexP=position;");
			sh.fragmentShader =
				"varying vec3 texP;\n" +
				gl.replace("varying vec3 wp;", "") +
				"\n" +
				sh.fragmentShader.replace("#include <color_fragment>", "#include <color_fragment>\nfloat mar=fb(texP.xy*7.+texP.z*3.);diffuseColor.rgb*=.52+mar*.96;");
		};
	flesh(
		beast,
		skin,
		[
			[0, -6, -2],
			[0, 0, -1],
			[0, 4, 0],
			[0, 6, 0],
			[0, 7, 0],
			[0, 9, 0],
		],
		[2, 3.1, 2.2, 3.23, 2.24, 1.6],
		0.72,
	);
	ell(beast, belly, 0, 4.65, 1.12, 1.94, 3.7, 1.15);
	for (let j = 0; j < 10; j++)
		tube(
			beast,
			ridge,
			[
				[-1.42, 7.56 - j * 0.53, 1.68],
				[-0.92, 7.2 - j * 0.53, 2.1 - 0.022 * (j - 5) ** 2],
				[0, 7 - j * 0.53, 2.28 - 0.03 * (j - 4.5) ** 2],
				[0.92, 7.2 - j * 0.53, 2.1 - 0.022 * (j - 5) ** 2],
				[1.42, 7.56 - j * 0.53, 1.68],
			],
			0.079,
		);
	let head = group(beast);
	head.position.set(0, 8.85, 0.8);
	surf(head, skin, 110, 48, (u, v) => {
		let x = u * 2 - 1,
			a = v * pi * 2,
			w = pow(max(0.00001, 1 - x * x), 0.68);
		return [x * 6.35, 3.18 * x ** 4 + cos(a) * w * (1.32 + 0.5 * Math.exp(-x * x * 13)), sin(a) * w * 2.12 - 0.78 * x * x];
	});
	ell(head, ridge, 0, -0.72, 0.32, 2.31, 1.48, 1.55);
	for (let s of [-1, 1]) {
		for (let i = 0; i < 3; i++)
			flesh(
				head,
				i ? skin : ridge,
				[
					[0, 1.28 - i * 0.33, 0.6 + i * 0.45],
					[s * 2, 1.15 - i * 0.24, 0.85 + i * 0.38],
					[s * 4, 0.93 - i * 0.15, 0.64 + i * 0.18],
					[s * 5.6, 2.13 - i * 0.07, -0.08],
					[s * 6.34, 3.18, -0.78],
				],
				[0.46, 0.38, 0.25, 0.17, 0.014],
			);
		let socket = group(head);
		socket.position.set(s * 1.61, 0.02, 1.88);
		socket.rotation.z = s * 0.28;
		socket.rotation.y = s * 0.23;
		ell(socket, black, 0, 0, 0, 1.02, 0.57, 0.29);
		ell(socket, eye, 0, 0, 0.195, 0.68, 0.32, 0.16);
		ell(socket, lamp, -s * 0.09, 0.05, 0.33, 0.36, 0.19, 0.05);
		ell(socket, black, 0, 0, 0.369, 0.067, 0.28, 0.04);
		let glow = new T.PointLight(0xff7c15, 3, 2.6);
		socket.add(glow);
		glow.position.set(0, 0.05, 0.62);
		flesh(
			head,
			ridge,
			[
				[0, 0.43, 2],
				[s * 1, 0.38, 2.24],
				[s * 2.45, 0.72, 1.83],
				[s * 4.65, 1.25, 0.7],
			],
			[0.18, 0.31, 0.31, 0.01],
		);
		for (let i = 0; i < 4; i++)
			flesh(
				head,
				belly,
				[
					[s * 0.18, -0.52 - i * 0.3, 2],
					[s * 1.2, -0.74 - i * 0.31, 1.88 - i * 0.12],
					[s * 2.5, -0.54 - i * 0.24, 1.37 - i * 0.13],
					[s * 3.7, -0.08, 1.12],
				],
				[0.07, 0.15, 0.12, 0.01],
			);
		for (let i = 0; i < 15; i++) {
			let x = 2.72 + i * 0.207;
			ell(head, spark, s * x, 3.18 * (x / 6.35) ** 4 - 0.055, 2.15 * (1 - (x / 6.35) ** 2) ** 0.68 - 0.78 * (x / 6.35) ** 2, 0.066, 0.056, 0.06);
		}
		for (let i = 0; i < 4; i++)
			flesh(
				beast,
				ridge,
				[
					[s * 1.45, 6.7 - i * 0.51, 1.16],
					[s * 2.66, 6.94 - i * 0.41, 0.5],
					[s * 3.48, 7.69 - i * 0.52, -0.85],
				],
				[0.64, 0.62, 0.01],
			);
	}
	let arms = [];
	for (let s of [-1, 1]) {
		let hand = group(S);
		ell(hand, skin, 0, 0, 0, 1.36, 0.67, 1.31);
		let fingers = [];
		for (let j = -2; j <= 2; j++) {
			let a = [
				[j * 0.43, 0, 0.22],
				[j * 0.68, -0.06, 1.22 - abs(j) * 0.14],
				[j * 0.89, -0.25, 2.17 - j * j * 0.19],
				[j * 0.98, -0.62, 2.65 - j * j * 0.23],
			];
			fingers.push(new T.CatmullRomCurve3(a.map((b) => V(...b))));
			flesh(hand, skin, a, [0.39, 0.35, 0.24, 0.06]);
			tube(
				hand,
				belly,
				a.map(([x, y, z]) => [x, y + 0.18, z]),
				0.056,
			);
		}
		for (let j = 0; j < 4; j++)
			surf(hand, fin, 14, 8, (u, v) => {
				let t = u * (0.88 - 0.16 * sin(v * pi));
				let q = fingers[j].getPoint(t).lerp(fingers[j + 1].getPoint(t), v);
				q.y -= 0.15 * sin(v * pi);
				return q.toArray();
			});
		arms.push({ s, hand, g: group() });
	}
	let foam = mat(0xb9ebf5, 0.05, 0.22),
		drops = [],
		obj = new T.Object3D();
	function splash(start, dur, x, z, rad, h, spread, count) {
		for (let i = 0; i < count; i++) {
			let a = r() * pi * 2,
				k = r(),
				b = rad * (0.66 + r() * 0.6),
				w = spread * (0.3 + r() * 0.8);
			drops.push([
				start + r() * dur,
				x + cos(a) * b,
				z + sin(a) * b,
				cos(a) * w,
				sin(a) * w,
				h * (0.23 + k * k * 0.9),
				0.023 + 0.102 * r() ** 3,
				22 + r() * 28,
			]);
		}
	}
	splash(40, 45, 0, -4.6, 3.25, 5.3, 3, 1750);
	splash(119.99, 10, 0, 0, 1.5, 5.9, 6, 2700);
	splash(133, 36, 0, 0, 2.55, 3.1, 4, 980);
	for (let s of [-1, 1]) splash(0, 237, s * 9, 0, 1.43, 1.3, 1, 850);
	let spray = new T.InstancedMesh(new T.SphereGeometry(1, 6, 4), foam, drops.length);
	spray.frustumCulled = false;
	S.add(spray);
	let wreckage = group(),
		junk = [];
	for (let i = 0; i < 105; i++) {
		let d = 0.12 + r() ** 3 * 0.67,
			o = box(wreckage, [rust, red, dark, ...cargo][i % 8], 0, 0, 0, d, d * (0.2 + r() * 0.54), d * 0.62);
		junk.push([o, r() * 7, r() * 2 - 1, r() * 8, r() * 8 - 3, r() * 4 + 2, r() * 6]);
	}

	// Give the whole creature one pivot without disturbing its authored local space.
	const monster = group(),
		origin = group(monster);
	monster.position.set(0, 5, -5.2);
	origin.position.copy(monster.position).negate();
	origin.add(beast, ...arms.flatMap((a) => [a.g, a.hand]));
	const identify = (object, id, label, kind, extra = {}) => {
		object.name = id;
		Object.assign(object.userData, { label, kind, ...extra });
	};
	identify(ship, "ship", label("Cargo Ship", "화물선", "货船"), "ship", { aim: [0, 2.5, 0] });
	identify(parts[0], "stern", label("Stern", "선미", "船尾"), "mesh", { aim: [-7, 3, 0] });
	identify(parts[1], "bow", label("Bow", "선수", "船首"), "mesh", { aim: [7, 2, 0] });
	identify(monster, "tide", label("Crescent Beast", "초승달 괴수", "新月巨兽"), "creature", { aim: [0, 2.5, 0] });
	identify(head, "crown", label("Head", "머리", "头部"), "mesh");
	identify(spray, "spray", label("Sea Spray", "물보라", "浪花"), "effect", { pick: false });
	identify(wreckage, "debris", label("Debris", "파편", "碎片"), "effect");
	identify(oc, "water", label("Sea", "바다", "海面"), "water", { pick: false, locked: true });
	identify(sky, "sky", label("Sky", "하늘", "天空"), "sky", { pick: false, locked: true });
	// The ribbing of the containers shares a single draw call per material and parent.
	function batch(p) {
		const batches = new Map();
		for (const o of p.children) {
			if (o.isGroup) batch(o);
			if (o.geometry !== cube || torn.includes(o)) continue;
			if (!batches.has(o.material)) batches.set(o.material, []);
			batches.get(o.material).push(o);
		}
		for (const [material, items] of batches)
			if (items.length > 3) {
				const instance = new T.InstancedMesh(cube, material, items.length);
				items.forEach((o, i) => {
					o.updateMatrix();
					instance.setMatrixAt(i, o.matrix);
					p.remove(o);
				});
				p.add(instance);
			}
	}
	batch(ship);
	const shipX = f => min(0, (f - 120) * 0.028);
	function animate(f) {
		for (let o of torn) o.visible = f > 120;
		for (let [o, pos, s, j, i] of falling) {
			let u = sat((f - 121 - i * 26 - (1 - j) * 3) / 49);
			o.position.copy(pos).add(V(s * u * (j - 0.95), u * (11 + j * 2) - u * u * 23, (j + 0.26) * u * 5));
			o.rotation.set(u * 4 * j, u * 2, s * u * (j + 2.4));
		}
		let t = f / 24,
			b = sm(120, 169, f),
			late = sm(150, 239, f),
			up = sm(37, 92, f),
			lift = sm(61, 103, f),
			strike = sm(103, 127, f),
			pull = sm(135, 192, f);
		U.time.value = t;
		U.hit.value = sm(120, 128, f) * (1 - sm(146, 212, f));
		U.rise.value = sm(36, 60, f) * (1 - sm(74, 117, f));
		ship.position.set(shipX(f), 0.117 * sin((f - 120) * 0.105), 0);
		ship.rotation.z = 0.019 * sin(t * 1.8);
		ship.rotation.x = 0.035 * sin((f - 120) * 0.12);
		parts.forEach((p, i) => {
			let s = i * 2 - 1;
			p.position.set(s * (b * 1.72 + late * 1.1), -b * (i ? 2.48 : 2.05) - late * (i ? 1.16 : 0.72), s * b * 0.6);
			p.rotation.set(b * (i ? 0.34 : -0.34) + s * late * 0.15, s * b * 0.105, s * (0.34 * b + 0.11 * late + 0.065 * sin((f - 120) * 0.108) * b));
		});
		beast.position.set(0, -14 + up * 14 - 1.45 * sm(106, 131, f) + 1.36 * pull + 0.16 * sin(t * 2), -5.2);
		head.rotation.x = 0.1 + strike * 0.24 - pull * 0.24;
		head.rotation.y = 0.15 * cos(t * 1.3);
		head.rotation.z = 0.065 * sin(t * 1.5);
		for (let a of arms) {
			let { s, g, hand } = a;
			for (let o of g.children) o.geometry.dispose();
			g.clear();
			let base = beast.position.clone(),
				sh = base.clone().add(V(s * 2.65, 6.15, 0)),
				el = base.clone().add(V(s * (s < 0 ? 6.7 - 2 * strike + 2 * pull : 6.5), s < 0 ? 4 + lift * 5.7 - strike * 4.5 : 4.65, -0.2 + up * 1.5)),
				h = hand.position;
			if (s < 0) {
				h.set(
					-7.6 + lift * 4.2 + 3.95 * strike - 5.8 * pull,
					base.y + 1.8 + lift * 9.2 - strike * 8.21 + pull * 1.62,
					-5.4 + sm(79, 104, f) * 5 + strike * 0.42 - sm(133, 175, f) * 4.25,
				);
				hand.rotation.set(-0.36 * (1 - lift) - 0.48 * lift * (1 - strike) - pull * 0.6, 0.25, 0);
			} else {
				h.copy(base).add(V(7.7, 1.8 + 0.32 * sin(t * 2), 4));
				hand.position.z -= 3.7;
				hand.rotation.set(0.6, -0.45, 0);
			}
			let mid = sh.clone().lerp(el, 0.5);
			mid.y += 0.45;
			let fore = el.clone().lerp(h, 0.42);
			fore.y += 0.28;
			let arr = [sh, mid, el, fore, h].map((v) => v.toArray());
			flesh(g, skin, arr, [1.45, 1.16, 0.84, 1.28, 0.67]);
			flesh(
				g,
				belly,
				arr.map(([x, y, z]) => [x, y - 0.23, z + 0.57]),
				[0.77, 0.66, 0.37, 0.78, 0.28],
			);
			flesh(g, ridge, [arr[2], arr[3], [el.x + s * 1.57, el.y + 1.6, el.z - 0.68]], [0.75, 0.68, 0.02]);
		}
		let n = 0;
		for (let [st, x, z, dx, dz, h, w, d] of drops) {
			let u = (f - st) / d;
			if (u < 0 || u > 1) continue;
			let wake = st < 120 && abs(x) > 7;
			obj.position.set(x + dx * u + (wake ? ship.position.x : 0), 4 * h * u * (1 - u) + (wake ? -0.45 : 0), z + dz * u);
			obj.scale.set(w, w * (1 + 3 * abs(1 - u * 2)), w);
			obj.rotation.z = -dx * 0.16 * (1 - u * 2);
			obj.updateMatrix();
			spray.setMatrixAt(n++, obj.matrix);
		}
		spray.count = n;
		spray.instanceMatrix.needsUpdate = true;
		for (let [o, delay, x, h, z, v, k] of junk) {
			let u = (f - 120 - delay) / 38;
			o.visible = u > 0 && u < 1.35;
			o.position.set(x * (1 + u * 7), 2 + u * (h + v) * 2 - 24 * u * u, z * u);
			o.rotation.set(u * v, u * h, u * k);
		}
	}
	function camera(f, cut) {
		let target = V();
		if (cut === 0) {
			C.position.set(19 - f * 0.136, 6.6 - f * 0.05, 22 + f * 0.06);
			target.set(shipX(f), 2.54, 0);
			C.fov = 32;
		} else if (cut === 1) {
			C.position.set(-3 + (f - 56) * 0.055, 5.7 + (f - 56) * 0.012, 26.6 - (f - 56) * 0.026);
			target.set(0, 4.22 + 1.13 * sm(56, 94, f) - 1.27 * sm(112, 134, f), -1.2);
			C.fov = 36;
		} else {
			C.position.set(11 - (f - 164) * 0.092, 10.8 - (f - 164) * 0.052, 27.6 + (f - 164) * 0.035);
			target.set(0, 4.32, -1);
			C.fov = 35;
		}
		let shake = sm(120, 122, f) * (1 - sm(122, 141, f));
		C.position.y += shake * 0.29 * sin(f * 1.7);
		C.lookAt(target);
		C.updateProjectionMatrix();
		return target;
	}
	return {
		scene: S,
		camera: C,
		id: "crescent-sea",
		title: label("Crescent Sea", "초승달의 바다", "新月之海"),
		editor: { position: [4.15, 8.2, 29], target: [-0.45, 4.9, -1.2], width: 30 },
		fps: 24,
		frames: 240,
		poster: 97,
		cuts: [
			{ start: 0, name: label("Voyage", "항해", "启航"), keys: [26] },
			{ start: 56, name: label("Emergence", "출현", "现身"), keys: [68, 82, 94, 112, ...Array.from({ length: 22 }, (_, i) => 120 + i)] },
			{ start: 164, name: label("Aftermath", "여파", "余波"), keys: [201] },
		],
		focus: [0, 4, 0],
		span: 42,
		frame: animate,
		cameraFrame: camera,
	};
}
