import { render } from "@testing-library/svelte";
import { createRawSnippet } from "svelte";
import RemoteGroup from "../../../components/sidebar/RemoteGroup.svelte";
import type { GroupState } from "../../../lib/refs/ref-visibility.js";

export function showRemoteGroup(
	groupState: GroupState,
	{ filtered } = { filtered: false },
) {
	render(RemoteGroup, {
		props: {
			name: "origin",
			filtered,
			groupState,
			ontogglevisibility: () => {},
			children: createRawSnippet(() => ({
				render: () => "<p>its branches</p>",
			})),
		},
	});
}
