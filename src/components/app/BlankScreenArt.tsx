import folderArt from "../../assets/blank-screen-folder.json";

export function BlankScreenArt() {
	return (
		<div className="blankScreenArt" aria-hidden="true">
			{Object.entries(folderArt).map(([scheme, layers]) => (
				<div key={scheme} className="blankScreenArtVariant" data-scheme={scheme}>
					{layers.map(({ phase, paths }) => (
						<svg
							key={phase}
							className="blankScreenArtLayer"
							viewBox="-0.5 -0.5 180 132"
							data-phase={phase}
						>
							{paths.map(({ tone, dots }) => (
								<path key={tone} d={dots} data-tone={tone} />
							))}
						</svg>
					))}
				</div>
			))}
		</div>
	);
}
