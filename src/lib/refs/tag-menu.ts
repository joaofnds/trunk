import type { RemoteName } from "../command-replies.js";
import { popupMenu } from "../native-menu.js";

/** What a tag's context menu entry does to the tag. */
export type TagAction =
	| { readonly kind: "push"; readonly remote: RemoteName }
	| { readonly kind: "delete" }
	| { readonly kind: "delete_remote"; readonly remote: RemoteName };

export interface TagMenuEntry {
	readonly text: string;
	readonly action: TagAction;
	readonly enabled: boolean;
}

/**
 * A tag's context menu, as groups a separator divides: a push to each remote,
 * then the deletes. A local delete alone comes back with the next fetch from a
 * remote that still has the tag, so each remote gets a delete of its own.
 * While a remote operation runs, the entries that talk to a remote are off.
 */
export function tagMenuEntriesOf(
	tag: string,
	remotes: readonly RemoteName[],
	remoteBusy: boolean,
): TagMenuEntry[][] {
	const onRemote = (text: string, action: TagAction): TagMenuEntry => ({
		text,
		action,
		enabled: !remoteBusy,
	});
	const local: TagMenuEntry = {
		text: remotes.length > 0 ? `Delete ${tag} locally` : `Delete ${tag}`,
		action: { kind: "delete" },
		enabled: true,
	};
	const deletes = [
		local,
		...remotes.map((remote) =>
			onRemote(`Delete ${tag} from ${remote}`, {
				kind: "delete_remote",
				remote,
			}),
		),
	];
	if (remotes.length === 0) return [deletes];

	const pushes = remotes.map((remote) =>
		onRemote(`Push ${tag} to ${remote}`, { kind: "push", remote }),
	);
	return [pushes, deletes];
}

/** Opens `groups` as a native context menu, calling `pick` with the chosen action. */
export async function popupTagMenu(
	groups: TagMenuEntry[][],
	pick: (action: TagAction) => void | Promise<void>,
): Promise<void> {
	await popupMenu(
		groups.map((group) =>
			group.map(({ text, enabled, action }) => ({
				text,
				enabled,
				action: () => pick(action),
			})),
		),
	);
}
