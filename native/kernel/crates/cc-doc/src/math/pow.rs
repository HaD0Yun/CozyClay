//! `Math.pow` and `x ** y`, correctly rounded.
//!
//! The JS engine takes its power function from the platform's C library, so the JS's own result differs between
//! machines (and is not correctly rounded on any of them in a few cases in a thousand). No one algorithm can give
//! every platform's bits; this one gives the correctly rounded result, the platform-free best: x^y = exp(y ln x)
//! carried in double-double arithmetic (about 95 bits), then rounded once. A result whose exact value is a halfway
//! point between two doubles (x^3 of 54 bits, for one) is recognised in integer arithmetic and rounds to the even
//! one; only an inexact value within about 2^-95 of a halfway point could still round the other way.
//! The special cases (zeros, infinities, NaN, negative bases) are the ECMAScript ones.

/// A value as an unevaluated sum hi + lo, |lo| <= ulp(hi) / 2.
#[derive(Clone, Copy)]
struct Dd {
	hi: f64,
	lo: f64,
}

#[inline(always)]
fn two_sum(a: f64, b: f64) -> Dd {
	let s = a + b;
	let bb = s - a;
	let e = (a - (s - bb)) + (b - bb);
	Dd { hi: s, lo: e }
}
#[inline(always)]
fn fast_two_sum(a: f64, b: f64) -> Dd {
	let s = a + b;
	Dd { hi: s, lo: b - (s - a) }
}
#[inline(always)]
fn two_prod(a: f64, b: f64) -> Dd {
	let p = a * b;
	Dd { hi: p, lo: a.mul_add(b, -p) }
}
fn add(a: Dd, b: Dd) -> Dd {
	let s = two_sum(a.hi, b.hi);
	let t = two_sum(a.lo, b.lo);
	let s = fast_two_sum(s.hi, s.lo + t.hi);
	fast_two_sum(s.hi, s.lo + t.lo)
}
fn add_f(a: Dd, b: f64) -> Dd {
	let s = two_sum(a.hi, b);
	fast_two_sum(s.hi, s.lo + a.lo)
}
fn mul(a: Dd, b: Dd) -> Dd {
	let p = two_prod(a.hi, b.hi);
	fast_two_sum(p.hi, p.lo + (a.hi * b.lo + a.lo * b.hi))
}
fn mul_f(a: Dd, b: f64) -> Dd {
	let p = two_prod(a.hi, b);
	fast_two_sum(p.hi, p.lo + a.lo * b)
}
/// a / b to about 2^-104 (three partial quotients).
fn div(a: Dd, b: Dd) -> Dd {
	let q1 = a.hi / b.hi;
	let r = add(a, mul_f(b, -q1));
	let q2 = r.hi / b.hi;
	let r = add(r, mul_f(b, -q2));
	let q3 = r.hi / b.hi;
	add_f(fast_two_sum(q1, q2), q3)
}

/// ln 2 in three parts; the first has 32 significant bits, so k * LN2_1 is exact for |k| < 2^21.
const LN2_1: f64 = f64::from_bits(0x3FE62E42FEE00000);
const LN2_2: f64 = f64::from_bits(0x3DEA39EF35793C76);
const LN2_3: f64 = f64::from_bits(0x3A8CC01F97B57A08); // ln 2 - LN2_1 - LN2_2, rounded

// Tables (exact values rounded; written by an 80-digit decimal computation).
/// 1 / c for c = 1 + i / 64, i = -19..=27 (the slices of [sqrt(1/2), sqrt(2)) around each c), rounded to a double.
const INVC: [f64; 47] = [
	f64::from_bits(0x3FF6C16C16C16C17),
	f64::from_bits(0x3FF642C8590B2164),
	f64::from_bits(0x3FF5C9882B931057),
	f64::from_bits(0x3FF5555555555555),
	f64::from_bits(0x3FF4E5E0A72F0539),
	f64::from_bits(0x3FF47AE147AE147B),
	f64::from_bits(0x3FF4141414141414),
	f64::from_bits(0x3FF3B13B13B13B14),
	f64::from_bits(0x3FF3521CFB2B78C1),
	f64::from_bits(0x3FF2F684BDA12F68),
	f64::from_bits(0x3FF29E4129E4129E),
	f64::from_bits(0x3FF2492492492492),
	f64::from_bits(0x3FF1F7047DC11F70),
	f64::from_bits(0x3FF1A7B9611A7B96),
	f64::from_bits(0x3FF15B1E5F75270D),
	f64::from_bits(0x3FF1111111111111),
	f64::from_bits(0x3FF0C9714FBCDA3B),
	f64::from_bits(0x3FF0842108421084),
	f64::from_bits(0x3FF0410410410410),
	f64::from_bits(0x3FF0000000000000),
	f64::from_bits(0x3FEF81F81F81F820),
	f64::from_bits(0x3FEF07C1F07C1F08),
	f64::from_bits(0x3FEE9131ABF0B767),
	f64::from_bits(0x3FEE1E1E1E1E1E1E),
	f64::from_bits(0x3FEDAE6076B981DB),
	f64::from_bits(0x3FED41D41D41D41D),
	f64::from_bits(0x3FECD85689039B0B),
	f64::from_bits(0x3FEC71C71C71C71C),
	f64::from_bits(0x3FEC0E070381C0E0),
	f64::from_bits(0x3FEBACF914C1BAD0),
	f64::from_bits(0x3FEB4E81B4E81B4F),
	f64::from_bits(0x3FEAF286BCA1AF28),
	f64::from_bits(0x3FEA98EF606A63BE),
	f64::from_bits(0x3FEA41A41A41A41A),
	f64::from_bits(0x3FE9EC8E951033D9),
	f64::from_bits(0x3FE999999999999A),
	f64::from_bits(0x3FE948B0FCD6E9E0),
	f64::from_bits(0x3FE8F9C18F9C18FA),
	f64::from_bits(0x3FE8ACB90F6BF3AA),
	f64::from_bits(0x3FE8618618618618),
	f64::from_bits(0x3FE8181818181818),
	f64::from_bits(0x3FE7D05F417D05F4),
	f64::from_bits(0x3FE78A4C8178A4C8),
	f64::from_bits(0x3FE745D1745D1746),
	f64::from_bits(0x3FE702E05C0B8170),
	f64::from_bits(0x3FE6C16C16C16C17),
	f64::from_bits(0x3FE6816816816817),
];
/// -ln(INVC[i]) as a double-double (hi, lo).
const LOGC: [(f64, f64); 47] = [
	(f64::from_bits(0xBFD68AC83E9C6A15), f64::from_bits(0x3C6ACD8A9145FF44)),
	(f64::from_bits(0xBFD522AE0738A3D7), f64::from_bits(0xBC73840B263ACB43)),
	(f64::from_bits(0xBFD3C25277333183), f64::from_bits(0xBC7152D81AF5713A)),
	(f64::from_bits(0xBFD269621134DB91), f64::from_bits(0xBC7E0EFADD9DB02A)),
	(f64::from_bits(0xBFD1178E8227E47A), f64::from_bits(0xBC7B8CE2D07F1CB7)),
	(f64::from_bits(0xBFCF991C6CB3B37A), f64::from_bits(0xBC5ECCA0CDF30143)),
	(f64::from_bits(0xBFCD1037F2655E7B), f64::from_bits(0x3C53F3ADB7B71CBC)),
	(f64::from_bits(0xBFCA93ED3C8AD9E5), f64::from_bits(0xBC6BCAFA9DE97202)),
	(f64::from_bits(0xBFC823C16551A3C0), f64::from_bits(0xBC66DCD318F4187E)),
	(f64::from_bits(0xBFC5BF406B543DB0), f64::from_bits(0x3C21F5B44C0DF7F7)),
	(f64::from_bits(0xBFC365FCB0159014), f64::from_bits(0xBC6BEA08D2DCA256)),
	(f64::from_bits(0xBFC1178E8227E47A), f64::from_bits(0x3C50E63A5F01C693)),
	(f64::from_bits(0xBFBDA7276384469E), f64::from_bits(0xBC5401FA71733017)),
	(f64::from_bits(0xBFB9335E5D594988), f64::from_bits(0x3C5478A85704CCB7)),
	(f64::from_bits(0xBFB4D3115D207EAC), f64::from_bits(0xBC3DA7D0B1E10B2F)),
	(f64::from_bits(0xBFB08598B59E3A06), f64::from_bits(0x3C5DD7009902BF32)),
	(f64::from_bits(0xBFA894AA149FB34B), f64::from_bits(0x3C42BA0B44CFAEE5)),
	(f64::from_bits(0xBFA0415D89E74440), f64::from_bits(0xBC4C05CF1D753621)),
	(f64::from_bits(0xBF90205658935837), f64::from_bits(0xBC327C8E8416E717)),
	(f64::from_bits(0x0000000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3F8FC0A8B0FC03C4), f64::from_bits(0xBC183092C5964281)),
	(f64::from_bits(0x3F9F829B0E7832F8), f64::from_bits(0x3C333E3F04F1EF25)),
	(f64::from_bits(0x3FA77458F632DCFF), f64::from_bits(0x3C08D3CA87B92968)),
	(f64::from_bits(0x3FAF0A30C01162A8), f64::from_bits(0x3C485F325C5BBACD)),
	(f64::from_bits(0x3FB341D7961BD1D0), f64::from_bits(0xBC53599F227BECBB)),
	(f64::from_bits(0x3FB6F0D28AE56B4E), f64::from_bits(0xBC420DB323097324)),
	(f64::from_bits(0x3FBA926D3A4AD562), f64::from_bits(0xBC4D7A16EAB1E2AD)),
	(f64::from_bits(0x3FBE27076E2AF2EA), f64::from_bits(0xBC361578001E015A)),
	(f64::from_bits(0x3FC0D77E7CD08E5B), f64::from_bits(0x3C69A5DC5E9030AD)),
	(f64::from_bits(0x3FC29552F81FF521), f64::from_bits(0x3C6301771C407DC0)),
	(f64::from_bits(0x3FC44D2B6CCB7D1C), f64::from_bits(0x3C47D3D950F87E23)),
	(f64::from_bits(0x3FC5FF3070A793D6), f64::from_bits(0xBC5BC60EFAFC6F6C)),
	(f64::from_bits(0x3FC7AB890210D907), f64::from_bits(0xBC61072534A57E7D)),
	(f64::from_bits(0x3FC9525A9CF456B6), f64::from_bits(0xBC626FB3E2B1D1DA)),
	(f64::from_bits(0x3FCAF3C94E80BFF3), f64::from_bits(0x3C6A3398064DF33E)),
	(f64::from_bits(0x3FCC8FF7C79A9A20), f64::from_bits(0xBC64F689F8434011)),
	(f64::from_bits(0x3FCE27076E2AF2E8), f64::from_bits(0xBC461578001E015E)),
	(f64::from_bits(0x3FCFB9186D5E3E29), f64::from_bits(0x3C6355519B0DE535)),
	(f64::from_bits(0x3FD0A324E27390E2), f64::from_bits(0x3C7BDCFDE8061C03)),
	(f64::from_bits(0x3FD1675CABABA60F), f64::from_bits(0x3C2CE63EAB883727)),
	(f64::from_bits(0x3FD22941FBCF7966), f64::from_bits(0xBC5DBD7AC258A2BD)),
	(f64::from_bits(0x3FD2E8E2BAE11D31), f64::from_bits(0xBC61E99B72BD7BF2)),
	(f64::from_bits(0x3FD3A64C556945EA), f64::from_bits(0x3C3CBCD735D03424)),
	(f64::from_bits(0x3FD4618BC21C5EC2), f64::from_bits(0xBC27A42642661C62)),
	(f64::from_bits(0x3FD51AAD872DF82E), f64::from_bits(0xBC7D8DB0A7CC1543)),
	(f64::from_bits(0x3FD5D1BDBF5809CA), f64::from_bits(0xBC77DC9C7C23801F)),
	(f64::from_bits(0x3FD686C81E9B14AD), f64::from_bits(0x3C7710AF840538E3)),
];
/// 2^(j / 64) as a double-double (hi, lo).
const EXP2J: [(f64, f64); 64] = [
	(f64::from_bits(0x3FF0000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3FF02C9A3E778061), f64::from_bits(0xBC719083535B085D)),
	(f64::from_bits(0x3FF059B0D3158574), f64::from_bits(0x3C8D73E2A475B465)),
	(f64::from_bits(0x3FF0874518759BC8), f64::from_bits(0x3C6186BE4BB284FF)),
	(f64::from_bits(0x3FF0B5586CF9890F), f64::from_bits(0x3C98A62E4ADC610B)),
	(f64::from_bits(0x3FF0E3EC32D3D1A2), f64::from_bits(0x3C403A1727C57B53)),
	(f64::from_bits(0x3FF11301D0125B51), f64::from_bits(0xBC96C51039449B3A)),
	(f64::from_bits(0x3FF1429AAEA92DE0), f64::from_bits(0xBC932FBF9AF1369E)),
	(f64::from_bits(0x3FF172B83C7D517B), f64::from_bits(0xBC819041B9D78A76)),
	(f64::from_bits(0x3FF1A35BEB6FCB75), f64::from_bits(0x3C8E5B4C7B4968E4)),
	(f64::from_bits(0x3FF1D4873168B9AA), f64::from_bits(0x3C9E016E00A2643C)),
	(f64::from_bits(0x3FF2063B88628CD6), f64::from_bits(0x3C8DC775814A8495)),
	(f64::from_bits(0x3FF2387A6E756238), f64::from_bits(0x3C99B07EB6C70573)),
	(f64::from_bits(0x3FF26B4565E27CDD), f64::from_bits(0x3C82BD339940E9D9)),
	(f64::from_bits(0x3FF29E9DF51FDEE1), f64::from_bits(0x3C8612E8AFAD1255)),
	(f64::from_bits(0x3FF2D285A6E4030B), f64::from_bits(0x3C90024754DB41D5)),
	(f64::from_bits(0x3FF306FE0A31B715), f64::from_bits(0x3C86F46AD23182E4)),
	(f64::from_bits(0x3FF33C08B26416FF), f64::from_bits(0x3C932721843659A6)),
	(f64::from_bits(0x3FF371A7373AA9CB), f64::from_bits(0xBC963AEABF42EAE2)),
	(f64::from_bits(0x3FF3A7DB34E59FF7), f64::from_bits(0xBC75E436D661F5E3)),
	(f64::from_bits(0x3FF3DEA64C123422), f64::from_bits(0x3C8ADA0911F09EBC)),
	(f64::from_bits(0x3FF4160A21F72E2A), f64::from_bits(0xBC5EF3691C309278)),
	(f64::from_bits(0x3FF44E086061892D), f64::from_bits(0x3C489B7A04EF80D0)),
	(f64::from_bits(0x3FF486A2B5C13CD0), f64::from_bits(0x3C73C1A3B69062F0)),
	(f64::from_bits(0x3FF4BFDAD5362A27), f64::from_bits(0x3C7D4397AFEC42E2)),
	(f64::from_bits(0x3FF4F9B2769D2CA7), f64::from_bits(0xBC94B309D25957E3)),
	(f64::from_bits(0x3FF5342B569D4F82), f64::from_bits(0xBC807ABE1DB13CAD)),
	(f64::from_bits(0x3FF56F4736B527DA), f64::from_bits(0x3C99BB2C011D93AD)),
	(f64::from_bits(0x3FF5AB07DD485429), f64::from_bits(0x3C96324C054647AD)),
	(f64::from_bits(0x3FF5E76F15AD2148), f64::from_bits(0x3C9BA6F93080E65E)),
	(f64::from_bits(0x3FF6247EB03A5585), f64::from_bits(0xBC9383C17E40B497)),
	(f64::from_bits(0x3FF6623882552225), f64::from_bits(0xBC9BB60987591C34)),
	(f64::from_bits(0x3FF6A09E667F3BCD), f64::from_bits(0xBC9BDD3413B26456)),
	(f64::from_bits(0x3FF6DFB23C651A2F), f64::from_bits(0xBC6BBE3A683C88AB)),
	(f64::from_bits(0x3FF71F75E8EC5F74), f64::from_bits(0xBC816E4786887A99)),
	(f64::from_bits(0x3FF75FEB564267C9), f64::from_bits(0xBC90245957316DD3)),
	(f64::from_bits(0x3FF7A11473EB0187), f64::from_bits(0xBC841577EE04992F)),
	(f64::from_bits(0x3FF7E2F336CF4E62), f64::from_bits(0x3C705D02BA15797E)),
	(f64::from_bits(0x3FF82589994CCE13), f64::from_bits(0xBC9D4C1DD41532D8)),
	(f64::from_bits(0x3FF868D99B4492ED), f64::from_bits(0xBC9FC6F89BD4F6BA)),
	(f64::from_bits(0x3FF8ACE5422AA0DB), f64::from_bits(0x3C96E9F156864B27)),
	(f64::from_bits(0x3FF8F1AE99157736), f64::from_bits(0x3C85CC13A2E3976C)),
	(f64::from_bits(0x3FF93737B0CDC5E5), f64::from_bits(0xBC675FC781B57EBC)),
	(f64::from_bits(0x3FF97D829FDE4E50), f64::from_bits(0xBC9D185B7C1B85D1)),
	(f64::from_bits(0x3FF9C49182A3F090), f64::from_bits(0x3C7C7C46B071F2BE)),
	(f64::from_bits(0x3FFA0C667B5DE565), f64::from_bits(0xBC9359495D1CD533)),
	(f64::from_bits(0x3FFA5503B23E255D), f64::from_bits(0xBC9D2F6EDB8D41E1)),
	(f64::from_bits(0x3FFA9E6B5579FDBF), f64::from_bits(0x3C90FAC90EF7FD31)),
	(f64::from_bits(0x3FFAE89F995AD3AD), f64::from_bits(0x3C97A1CD345DCC81)),
	(f64::from_bits(0x3FFB33A2B84F15FB), f64::from_bits(0xBC62805E3084D708)),
	(f64::from_bits(0x3FFB7F76F2FB5E47), f64::from_bits(0xBC75584F7E54AC3B)),
	(f64::from_bits(0x3FFBCC1E904BC1D2), f64::from_bits(0x3C823DD07A2D9E84)),
	(f64::from_bits(0x3FFC199BDD85529C), f64::from_bits(0x3C811065895048DD)),
	(f64::from_bits(0x3FFC67F12E57D14B), f64::from_bits(0x3C92884DFF483CAD)),
	(f64::from_bits(0x3FFCB720DCEF9069), f64::from_bits(0x3C7503CBD1E949DB)),
	(f64::from_bits(0x3FFD072D4A07897C), f64::from_bits(0xBC9CBC3743797A9C)),
	(f64::from_bits(0x3FFD5818DCFBA487), f64::from_bits(0x3C82ED02D75B3707)),
	(f64::from_bits(0x3FFDA9E603DB3285), f64::from_bits(0x3C9C2300696DB532)),
	(f64::from_bits(0x3FFDFC97337B9B5F), f64::from_bits(0xBC91A5CD4F184B5C)),
	(f64::from_bits(0x3FFE502EE78B3FF6), f64::from_bits(0x3C839E8980A9CC8F)),
	(f64::from_bits(0x3FFEA4AFA2A490DA), f64::from_bits(0xBC9E9C23179C2893)),
	(f64::from_bits(0x3FFEFA1BEE615A27), f64::from_bits(0x3C9DC7F486A4B6B0)),
	(f64::from_bits(0x3FFF50765B6E4540), f64::from_bits(0x3C99D3E12DD8A18B)),
	(f64::from_bits(0x3FFFA7C1819E90D8), f64::from_bits(0x3C874853F3A5931E)),
];
/// 1 / n! for n = 0..=12 as double-doubles (hi, lo).
const INV_FACT: [(f64, f64); 13] = [
	(f64::from_bits(0x3FF0000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3FF0000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3FE0000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3FC5555555555555), f64::from_bits(0x3C65555555555555)),
	(f64::from_bits(0x3FA5555555555555), f64::from_bits(0x3C45555555555555)),
	(f64::from_bits(0x3F81111111111111), f64::from_bits(0x3C01111111111111)),
	(f64::from_bits(0x3F56C16C16C16C17), f64::from_bits(0xBBEF49F49F49F49F)),
	(f64::from_bits(0x3F2A01A01A01A01A), f64::from_bits(0x3B6A01A01A01A01A)),
	(f64::from_bits(0x3EFA01A01A01A01A), f64::from_bits(0x3B3A01A01A01A01A)),
	(f64::from_bits(0x3EC71DE3A556C734), f64::from_bits(0xBB6C154F8DDC6C00)),
	(f64::from_bits(0x3E927E4FB7789F5C), f64::from_bits(0x3B3CBBC05B4FA99A)),
	(f64::from_bits(0x3E5AE64567F544E4), f64::from_bits(0xBAFC062E06D1F209)),
	(f64::from_bits(0x3E21EED8EFF8D898), f64::from_bits(0xBAC2AEC959E14C06)),
];
/// 1 / (2k + 1) for k = 0..=8 as double-doubles (hi, lo).
const INV_ODD: [(f64, f64); 9] = [
	(f64::from_bits(0x3FF0000000000000), f64::from_bits(0x0000000000000000)),
	(f64::from_bits(0x3FD5555555555555), f64::from_bits(0x3C75555555555555)),
	(f64::from_bits(0x3FC999999999999A), f64::from_bits(0xBC6999999999999A)),
	(f64::from_bits(0x3FC2492492492492), f64::from_bits(0x3C62492492492492)),
	(f64::from_bits(0x3FBC71C71C71C71C), f64::from_bits(0x3C5C71C71C71C71C)),
	(f64::from_bits(0x3FB745D1745D1746), f64::from_bits(0xBC4745D1745D1746)),
	(f64::from_bits(0x3FB3B13B13B13B14), f64::from_bits(0xBC53B13B13B13B14)),
	(f64::from_bits(0x3FB1111111111111), f64::from_bits(0x3C31111111111111)),
	(f64::from_bits(0x3FAE1E1E1E1E1E1E), f64::from_bits(0x3C2E1E1E1E1E1E1E)),
];
/// ln 2 / 64 in three parts; the first has 32 significant bits (k * LN2_64_1 exact for |k| < 2^21).
const LN2_64_1: f64 = f64::from_bits(0x3F862E42FEE00000);
const LN2_64_2: f64 = f64::from_bits(0x3D8A39EF35793C76);
const LN2_64_3: f64 = f64::from_bits(0x3A2CC01F97B57A08);
const INV_LN2_64: f64 = f64::from_bits(0x40571547652B82FE);

#[inline(always)]
fn dd(c: (f64, f64)) -> Dd {
	Dd { hi: c.0, lo: c.1 }
}

/// ln of a positive finite double, as a double-double (relative error about 2^-104).
fn ln_dd(x: f64) -> Dd {
	let mut x = x;
	let mut e: i32 = 0;
	if x < f64::MIN_POSITIVE {
		x *= f64::from_bits(0x4350000000000000); // 2^54
		e -= 54;
	}
	let bits = x.to_bits();
	e += ((bits >> 52) & 0x7ff) as i32 - 1023;
	let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000); // [1, 2)
	if m > core::f64::consts::SQRT_2 {
		m *= 0.5;
		e += 1;
	}
	// m = c (1 + r) with c = 1 + i/64 nearest m; r = m / c - 1 exactly as a double-double
	let i = ((m - 1.0) * 64.0 + 0.5).floor() as i32;
	let invc = INVC[(i + 19) as usize];
	let p = two_prod(m, invc);
	let r = fast_two_sum(p.hi - 1.0, p.lo); // p.hi - 1 is exact
	// ln(1 + r) = 2 atanh(s), s = r / (2 + r), |s| < 2^-7.5: the sum over k of s^2k / (2k + 1), k = 0..=8
	let s = div(r, add_f(r, 2.0));
	let t = mul(s, s);
	// k = 4..=8 in plain doubles (each term under 2^-60 of the sum, so its rounding is under 2^-113), then k = 3..=0
	let th = t.hi;
	let tail = th * (INV_ODD[4].0 + th * (INV_ODD[5].0 + th * (INV_ODD[6].0 + th * (INV_ODD[7].0 + th * INV_ODD[8].0))));
	let mut acc = add_f(dd(INV_ODD[3]), tail);
	let mut k = 2;
	while k >= 0 {
		acc = add(mul(acc, t), dd(INV_ODD[k as usize]));
		k -= 1;
	}
	let ln_1r = mul_f(mul(s, acc), 2.0);
	let ln_m = add(dd(LOGC[(i + 19) as usize]), ln_1r);
	if e == 0 {
		return ln_m;
	}
	let ef = e as f64;
	let a = Dd { hi: ef * LN2_1, lo: 0.0 }; // exact
	let b = add(two_prod(ef, LN2_2), Dd { hi: ef * LN2_3, lo: 0.0 });
	add(add(a, b), ln_m)
}

/// exp of a double-double w with |w| < 746; returns (q, e) with exp(w) = 2^q (e.hi + e.lo).
fn exp_dd(w: Dd) -> (i32, Dd) {
	let k = (w.hi * INV_LN2_64).round_ties_even();
	// r = w - k ln2/64, |r| < 0.0055
	let r = add_f(w, -k * LN2_64_1); // k * LN2_64_1 exact
	let r = add(r, two_prod(-k, LN2_64_2));
	let r = add_f(r, -k * LN2_64_3);
	// exp(r): the sum over n of r^n / n!, n = 0..=12
	// n = 7..=12 in plain doubles (each term under 2^-65, its rounding under 2^-118), then n = 6..=0
	let rh = r.hi;
	let tail = rh * (INV_FACT[7].0 + rh * (INV_FACT[8].0 + rh * (INV_FACT[9].0 + rh * (INV_FACT[10].0 + rh * (INV_FACT[11].0 + rh * INV_FACT[12].0)))));
	let mut acc = add_f(dd(INV_FACT[6]), tail);
	let mut n = 5;
	while n >= 0 {
		acc = add(mul(acc, r), dd(INV_FACT[n as usize]));
		n -= 1;
	}
	let k = k as i32;
	(k.div_euclid(64), mul(dd(EXP2J[k.rem_euclid(64) as usize]), acc))
}

/// A point halfway between two neighbouring results, `odd * 2^exp`, that the approximation lies too close to for
/// its error to decide the rounding.
type Halfway = Option<(u64, i32)>;

/// Distance under which an approximation (relative error about 2^-95) cannot tell which side of a halfway point
/// the exact value lies on, in units of the result's last place.
const NEAR: f64 = 1.0 / (1u64 << 35) as f64;

/// 2^k (e.hi + e.lo), rounded once (also where the result is subnormal), and the halfway point it lies close to.
fn scale(k: i32, e: Dd) -> (f64, Halfway) {
	let e = fast_two_sum(e.hi, e.lo); // e.hi is now the rounded sum
	let top = k + ((e.hi.to_bits() >> 52) & 0x7ff) as i32 - 1023; // exponent of the result
	if top > 1023 {
		return (f64::INFINITY, None);
	}
	if top >= -1022 {
		// normal: exact. e.hi = mant 2^ex with mant in [2^52, 2^53); a last place is 2^ex
		let bits = e.hi.to_bits();
		let mant = (bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
		let ex = ((bits >> 52) & 0x7ff) as i32 - 1075;
		let place = libm::scalbn(1.0, ex);
		let up = e.lo - 0.5 * place;
		let below = if mant == 1 << 52 { 0.25 } else { 0.5 };
		let down = e.lo + below * place;
		let halfway = if up.abs() < NEAR * place {
			Some((2 * mant + 1, ex - 1 + k))
		} else if down.abs() < NEAR * place {
			if mant == 1 << 52 {
				Some((4 * mant - 1, ex - 2 + k))
			} else {
				Some((2 * mant - 1, ex - 1 + k))
			}
		} else {
			None
		};
		return (libm::scalbn(e.hi, k), halfway);
	}
	if top < -1076 {
		return (0.0, None);
	}
	// subnormal: round 2^(k + 1074) e to an integer once, ties to even
	let v = Dd { hi: libm::scalbn(e.hi, k + 1074), lo: libm::scalbn(e.lo, k + 1074) };
	let mut n = v.hi.round_ties_even();
	let d = (v.hi - n) + v.lo;
	let halfway = if (d - 0.5).abs() < NEAR {
		Some((2 * n as u64 + 1, -1075))
	} else if (d + 0.5).abs() < NEAR && n >= 1.0 {
		Some((2 * n as u64 - 1, -1075))
	} else {
		None
	};
	if d > 0.5 || (d == 0.5 && (n * 0.5).fract() != 0.0) {
		n += 1.0;
	} else if d < -0.5 || (d == -0.5 && (n * 0.5).fract() != 0.0) {
		n -= 1.0;
	}
	(n * f64::from_bits(1), halfway) // n 2^-1074, exact
}

/// Whether x^y (x > 0 finite, y finite) is exactly `odd * 2^exp`. Only y = n / 2^j with n > 0 and j <= 5 can give
/// a halfway point (x must then be a 2^j-th power with an odd part over 1); then x^y = M exactly when
/// x^n = M^(2^j), compared in integers.
fn is_exactly(x: f64, y: f64, odd: u64, exp: i32) -> bool {
	if !(y > 0.0) {
		return false;
	}
	let mut j = 0;
	let mut n = y;
	while n.trunc() != n {
		if j == 5 {
			return false;
		}
		n *= 2.0;
		j += 1;
	}
	// x = xo 2^xe with xo odd
	let bits = x.to_bits();
	let (mut xo, mut xe) = if bits >> 52 == 0 { (bits, -1074) } else { ((bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000, ((bits >> 52) as i32) - 1075) };
	let tz = xo.trailing_zeros();
	xo >>= tz;
	xe += tz as i32;
	if xo == 1 {
		return false; // x^y is a power of two, never halfway
	}
	// odd^(2^j) has at most 64 * 2^5 bits; xo^n is longer once n log2(xo) passes that
	let xbits = 64 - xo.leading_zeros();
	if n * (xbits - 1) as f64 > 2100.0 {
		return false;
	}
	let n = n as u64;
	if (exp as i64) << j != xe as i64 * n as i64 {
		return false;
	}
	let mut m = vec![odd];
	for _ in 0..j {
		m = big_mul(&m, &m);
	}
	big_pow(xo, n) == m
}
fn big_mul(a: &[u64], b: &[u64]) -> Vec<u64> {
	let mut out = vec![0u64; a.len() + b.len()];
	for (i, &x) in a.iter().enumerate() {
		let mut carry = 0u128;
		for (k, &y) in b.iter().enumerate() {
			let t = out[i + k] as u128 + x as u128 * y as u128 + carry;
			out[i + k] = t as u64;
			carry = t >> 64;
		}
		out[i + b.len()] = carry as u64;
	}
	while out.len() > 1 && *out.last().unwrap() == 0 {
		out.pop();
	}
	out
}
fn big_pow(x: u64, mut n: u64) -> Vec<u64> {
	let mut acc = vec![1u64];
	let mut base = vec![x];
	while n > 0 {
		if n & 1 == 1 {
			acc = big_mul(&acc, &base);
		}
		n >>= 1;
		if n > 0 {
			base = big_mul(&base, &base);
		}
	}
	acc
}

fn is_odd_integer(y: f64) -> bool {
	y.abs() < 9007199254740992.0 && y.trunc() == y && (y * 0.5).trunc() != y * 0.5
}

/// `Math.pow(x, y)` / `x ** y`.
pub fn pow(x: f64, y: f64) -> f64 {
	if y.is_nan() {
		return f64::NAN;
	}
	if y == 0.0 {
		return 1.0;
	}
	if y == 1.0 {
		return x;
	}
	if y == 2.0 {
		return x * x;
	}
	if y == -1.0 {
		return 1.0 / x;
	}
	if x.is_nan() {
		return f64::NAN;
	}
	let ax = x.abs();
	if y.is_infinite() {
		if ax == 1.0 {
			return f64::NAN;
		}
		return if (ax > 1.0) == (y > 0.0) { f64::INFINITY } else { 0.0 };
	}
	let negative = x.is_sign_negative() && is_odd_integer(y);
	if ax == 0.0 || ax.is_infinite() {
		let big = (ax == 0.0) == (y < 0.0);
		let r = if big { f64::INFINITY } else { 0.0 };
		return if negative { -r } else { r };
	}
	if x < 0.0 && y.trunc() != y {
		return f64::NAN;
	}
	if ax == 1.0 {
		return if negative { -1.0 } else { 1.0 };
	}
	if y == 0.5 {
		return ax.sqrt(); // x > 0 here
	}
	let l = ln_dd(ax);
	let rough = l.hi * y;
	let w = if rough.abs() > 1e4 { Dd { hi: rough, lo: 0.0 } } else { mul_f(l, y) };
	let r = if w.hi > 710.0 {
		f64::INFINITY
	} else if w.hi < -746.0 {
		0.0
	} else {
		let (k, e) = exp_dd(w);
		match scale(k, e) {
			// the exact value is a halfway point: ties to even (the neighbour whose last bit is 0)
			(_, Some((odd, exp))) if is_exactly(ax, y, odd, exp) => {
				let even = if (odd >> 1) & 1 == 0 { odd >> 1 } else { (odd >> 1) + 1 };
				libm::scalbn(even as f64, exp + 1)
			}
			(r, _) => r,
		}
	};
	if negative {
		-r
	} else {
		r
	}
}
