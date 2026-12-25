import type { Mac, Macs, Recent } from "../../lib/command-replies.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const online = (name: string): Mac => ({
	name,
	online: true,
	last_seen: null,
});

/** A tailnet with the user's Macs `names` on it. */
export function macsListed(...names: readonly string[]): Macs {
	return { kind: "listed", https: true, macs: names.map(online) };
}

/** What a Mac that shares answers with its recent `repositories`. */
export function sharing(
	...repositories: readonly { name: string; path: string }[]
): Recent {
	return { kind: "sharing", repositories, dropped: 0 };
}

/** Has `host` list `macs`, and each of them answer with what `answers` holds
 *  under its name. */
export function listMacs(
	host: RepositoryReadHost,
	macs: Macs,
	answers: Readonly<Record<string, Recent>> = {},
): void {
	host.seedResponse("list_macs", macs);
	host.answers(
		"machine_recent_repositories",
		({ machine }) => answers[machine],
	);
}
