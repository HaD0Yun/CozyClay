// Local pixel tests need a WebGPU implementation on headless Linux, including
// CPU-only runners. Respect an explicit choice of backend from the caller.
export function chromeLaunchFlags(localPixelTest) {
	const flags = String(process.env.QA_CHROME_FLAGS || process.env.CHROME_FLAGS || "").trim().split(/\s+/).filter(Boolean);
	if (flags.length || process.platform !== "linux" || !localPixelTest) return flags;
	return ["--enable-unsafe-webgpu", "--enable-features=Vulkan", "--use-angle=vulkan", "--disable-vulkan-surface", "--ignore-gpu-blocklist"];
}
