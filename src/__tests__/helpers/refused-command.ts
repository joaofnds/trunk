import type { CommandName } from "../../lib/invoke.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

export function refuseWith(
	host: RepositoryReadHost,
	command: CommandName,
	sent: unknown,
) {
	host.answers(command, () => {
		throw sent;
	});
}
