// Soft key shadows in the same pass. three r185's PCF filter takes five taps
// on a Vogel disk of shadow.radius texels, rotated per pixel by interleaved
// gradient noise; past a radius of about two texels those five taps show as a
// cross-hatched grain over every penumbra. A wider radius (stage.lighting
// shadowSoftness) therefore takes SOFT_SHADOW_TAPS taps instead, which keeps
// the same disk and noise rotation but averages the grain away. Radius 1 —
// every stage before the look was authorable — runs the original five-tap code
// unchanged, so studio frames stay pixel-identical.
//
// Evaluated against the alternatives: PCFSoftShadowMap is deprecated in r185
// (it falls back to PCF); VSMShadowMap blurs smoothly but loses contact shadows
// (a leg's shadow on a box beside it vanished), cannot shadow point lights, and
// is renderer-wide, so it would restyle the studio look too.
import { ShaderChunk } from "three";

const SOFT_SHADOW_TAPS = 16;
const tap = (index) => `texture( shadowMap, vec3( shadowCoord.xy + vogelDiskSample( ${index}, 5, phi ) * radius, shadowCoord.z ) )`;
const FIVE_TAPS = `shadow = (\n${[0, 1, 2, 3, 4].map((index) => `\t\t\t\t\t${tap(index)}`).join(" +\n")}\n\t\t\t\t) * 0.2;`;
// A lamp that looks some degrees wide (stage-shadow-fit.js, light.userData.lampSize) sends a negative radius: how far
// its edge moves over the map for a blocker one depth of the map away. The penumbra then comes from the scene: look
// for what stands in the way, take its mean distance, and filter as wide as the lamp looks from there. The map answers
// only comparisons, so each look closes in on its blocker by halving, on a scale of ratios.
const LOOKS = 8, LAMP_SAMPLES = 16;
const LAMP_TAPS = `if ( shadowRadius < 0.0 ) {
					vec3 across = dFdx( shadowCoord.xyz ), down = dFdy( shadowCoord.xyz );
					float area = across.x * down.y - across.y * down.x;
					vec2 plane = abs( area ) > 1e-14 ? vec2( down.y * across.z - across.y * down.z, across.x * down.z - down.x * across.z ) / area : vec2( 0.0 );
					float wide = - shadowRadius, nearest = texelSize.x / wide, far = max( shadowCoord.z, nearest * 1.01 ), found = 0.0, apart = 0.0;
					vec2 reach = vec2( 1.5 * texelSize.x );
					bool open = true;
					// An edge no wider than the map can show needs no search.
					if ( wide * far > reach.x ) {
						for ( int i = 0; i < ${LOOKS}; i ++ ) {
						// The first look is straight at the lamp.
						vec2 off = i == 0 ? vec2( 0.0 ) : vogelDiskSample( i, ${LOOKS}, phi ) * wide * far;
						vec3 there = vec3( shadowCoord.xy + off, shadowCoord.z + dot( plane, off ) );
						float hit = 1.0 - texture( shadowMap, there );
						if ( hit <= 0.0 ) continue;
						float low = log( nearest ), high = log( far );
						for ( int k = 0; k < 4; k ++ ) {
							float middle = 0.5 * ( low + high );
							if ( texture( shadowMap, vec3( there.xy, there.z - exp( middle ) ) ) < 0.5 ) low = middle; else high = middle;
						}
						found += hit;
						apart += hit * exp( low );
					}
					open = found > 0.0;
					if ( open ) reach = max( reach, vec2( wide * apart / found ) );
					}
					shadow = 1.0;
					if ( open ) {
						shadow = 0.0;
						for ( int i = 0; i < ${LAMP_SAMPLES}; i ++ ) {
							vec2 off = vogelDiskSample( i, ${LAMP_SAMPLES}, phi ) * reach;
							shadow += texture( shadowMap, vec3( shadowCoord.xy + off, shadowCoord.z + dot( plane, off ) ) );
						}
						shadow /= ${LAMP_SAMPLES}.0;
					}
				} else `;
const SOFT_TAPS = `if ( shadowRadius <= 1.0 ) {
					${FIVE_TAPS}
				} else {
					shadow = 0.0;
					for ( int i = 0; i < ${SOFT_SHADOW_TAPS}; i ++ ) shadow += texture( shadowMap, vec3( shadowCoord.xy + vogelDiskSample( i, ${SOFT_SHADOW_TAPS}, phi ) * radius, shadowCoord.z ) );
					shadow /= ${SOFT_SHADOW_TAPS}.0;
				}`;

/** Patch the directional/spot PCF filter once; answers whether the soft path is in. */
function installSoftShadows(chunks = ShaderChunk) {
	const source = chunks.shadowmap_pars_fragment;
	if (source.includes(SOFT_TAPS)) return true;
	// A three upgrade that rewrites the filter leaves the stock one in place.
	if (!source.includes(FIVE_TAPS)) return false;
	chunks.shadowmap_pars_fragment = source.replace(FIVE_TAPS, LAMP_TAPS + SOFT_TAPS);
	return true;
}

installSoftShadows();
