import { open } from "@tauri-apps/plugin-dialog";

export async function selectSpaceFolder(title: string): Promise<string | null> {
	const selection = await open({ title, directory: true, multiple: false });
	return selection || null;
}
