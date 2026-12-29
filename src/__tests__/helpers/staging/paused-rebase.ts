import { render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { setUpdateFrozen } from "../../../lib/update-freeze.js";
import { UpdatePreparation } from "../../../lib/updates/updates-lifecycle.js";
import { clockContext } from "../clock-context.js";
import { aRebase } from "../operations.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { anUpdatePermit } from "../update-permit.js";
import UpdateStagingHarness from "./update-staging-harness.svelte";

export async function openPausedRebase(
	host: RepositoryReadHost,
	message: string,
) {
	host.seedResponse("get_operation_state", aRebase({ message }));
	const installed: string[] = [];
	const preparation = new UpdatePreparation({
		prepare: async () => anUpdatePermit("permit"),
		drained: async () => {},
		install: async (version) => {
			installed.push(version);
		},
		abort: async () => {},
		freeze: () => setUpdateFrozen(true),
		unfreeze: () => setUpdateFrozen(false),
		settle: tick,
		setWaiting: () => {},
	});
	render(UpdateStagingHarness, {
		props: { preparation },
		context: clockContext(),
	});
	await screen.findByTestId("rebase-footer");
	await tick();

	return { preparation, installed };
}
