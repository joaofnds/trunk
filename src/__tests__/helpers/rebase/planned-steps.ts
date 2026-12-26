import type { RebaseAction } from "../../../lib/command-arguments.js";
import type { RebasePlan } from "../../../lib/rebase/rebase-plan.svelte.js";

export function decideSteps(
	plan: RebasePlan,
	...actions: readonly RebaseAction[]
) {
	for (const [index, action] of actions.entries()) {
		plan.act(plan.items[index].oid, action);
	}
}

export const stepMessages = (plan: RebasePlan) =>
	plan.steps.map(({ newMessage }) => newMessage);
