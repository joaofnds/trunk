import type { RemoteName } from "../command-replies.js";
import { popupMenu } from "../native-menu.js";

export type TagAction =
	| { readonly kind: "push"; readonly remote: RemoteName }
	| { readonly kind: "delete" }
	| { readonly kind: "delete_remote"; readonly remote: RemoteName };

export interface TagMenuEntry {
	readonly text: string;
	readonly action: TagAction;
	readonly enabled: boolean;
}

/** A local delete alone comes back with the next fetch from a remote that
 *  still has the tag, so each remote gets a delete of its own. */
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

export async function popupTagMenu(
	groups: readonly (readonly TagMenuEntry[])[],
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
