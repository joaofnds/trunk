import type { TagName } from "../command-arguments.js";
import type { RemoteName } from "../command-replies.js";
import { type MenuOpener, popupMenu } from "../native-menu.js";

export type TagAction =
	| { readonly kind: "push"; readonly remote: RemoteName }
	| { readonly kind: "delete" }
	| { readonly kind: "delete_remote"; readonly remote: RemoteName };

interface TagMenuEntry {
	readonly text: string;
	readonly action: TagAction;
	readonly enabled: boolean;
}

export function tagMenuEntriesOf(
	tag: TagName,
	remotes: readonly RemoteName[],
	{ remoteBusy }: { readonly remoteBusy: boolean },
): TagMenuEntry[][] {
	const onRemote = (text: string, action: TagAction): TagMenuEntry => ({
		text,
		action,
		enabled: !remoteBusy,
	});
	const local: TagMenuEntry = {
		text: remotes.length > 0 ? `Delete ${tag} Locally` : `Delete ${tag}`,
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
	opener: MenuOpener,
): Promise<void> {
	await popupMenu(
		groups.map((group) =>
			group.map(({ text, enabled, action }) => ({
				text,
				enabled,
				action: () => pick(action),
			})),
		),
		opener,
	);
}
