import type { Mac, Macs, Recent } from "../../../lib/command-replies.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

const online = (name: string): Mac => ({
	name,
	online: true,
	last_seen: null,
});

export function macsListed(...names: readonly string[]): Macs {
	return { kind: "listed", https: true, macs: names.map(online) };
}

export function sharing(
	...repositories: readonly { name: string; path: string }[]
): Recent {
	return { kind: "sharing", repositories, dropped: 0 };
}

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
