import { render } from "@testing-library/svelte";
import { type ComponentProps, flushSync } from "svelte";
import FolderPath from "../../../components/files/FolderPath.svelte";
import { reportSizes } from "../fake-resize-observer.js";

export function showFolderPathWithRoom(
	room: number,
	props: ComponentProps<typeof FolderPath>,
): void {
	const sizes = reportSizes(() => ({ width: room, height: 0 }));
	render(FolderPath, { props });

	sizes.report();
	flushSync();
}
