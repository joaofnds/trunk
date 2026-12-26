import { fireEvent, screen } from "@testing-library/svelte";
import { commitRow } from "../repo-view-host.js";

export async function pressInGraph(key: string): Promise<void> {
	const [graph] = screen
		.getAllByRole("listbox")
		.filter((list) => list.contains(commitRow("first")));

	await fireEvent.keyDown(graph, { key });
}
