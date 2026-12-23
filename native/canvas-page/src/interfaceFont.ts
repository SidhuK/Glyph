const FACES = { Regular: "400", Medium: "500", SemiBold: "600", Bold: "700" };

export function addInterfaceFont() {
	for (const [style, weight] of Object.entries(FACES)) {
		const file = new URL(`fonts/Geist/Geist-${style}.ttf`, document.baseURI);
		document.fonts.add(new FontFace("Geist", `url(${JSON.stringify(file.href)})`, { weight }));
	}
}
