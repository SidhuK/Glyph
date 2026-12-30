import { mountBlankScreenArt } from "./mountBlankScreenArt";

export function BlankScreenArt() {
	return (
		<>
			<canvas ref={mountBlankScreenArt} className="blankScreenArt" aria-hidden="true" />
			<div className="blankScreenArtBounds">
				<div className="blankScreenArtFrame" />
			</div>
		</>
	);
}
