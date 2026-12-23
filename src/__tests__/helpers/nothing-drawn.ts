import { createRawSnippet } from "svelte";

/** A snippet whose one element shows nothing, for a part the test does not look
 *  at. */
export const nothingDrawn = createRawSnippet(() => ({
	render: () => "<template></template>",
}));
