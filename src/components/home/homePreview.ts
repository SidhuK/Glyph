const PAPER_MARKS = /^[#>\-*\s]+|\[[ xX]\]\s/gm;

export function paperText(preview: string): string {
	return preview.replace(PAPER_MARKS, "");
}
