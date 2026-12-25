import { createRawSnippet } from "svelte";

export const nothingDrawn = createRawSnippet(() => ({
	render: () => "<template></template>",
}));
