import { useState } from "react";

export function TemplateThumb({ id }) {
	const src = `/thumbs/${id}-dark.webp`;
	const [failed, setFailed] = useState(null);
	if (failed === src) return null;
	return <img className="v2-start-art" src={src} alt="" aria-hidden="true" draggable="false" decoding="async" onError={() => setFailed(src)} />;
}

export function BrandMark() {
	return <img className="v2-start-brand-mark" src="/icons/icon-192.png" alt="" aria-hidden="true" draggable="false" width="26" height="26" />;
}
