import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import FolderPath from "../../../components/files/FolderPath.svelte";
import { showWithRoom } from "../shown-with-room.js";

export function showFolderPathWithRoom(
	room: number,
	props: ComponentProps<typeof FolderPath>,
): void {
	showWithRoom(room, () => render(FolderPath, { props }));
}
