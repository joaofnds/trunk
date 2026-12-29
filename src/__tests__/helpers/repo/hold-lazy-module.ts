import { screen } from "@testing-library/svelte";
import { expect } from "vitest";
import { repoPanels } from "../../../components/repo/repo-panels.js";

export function holdLazyModule(
	component: keyof typeof repoPanels,
	label: string,
) {
	const request = Promise.withResolvers<never>();
	const entered = Promise.withResolvers<void>();
	const load = () => {
		entered.resolve();
		return request.promise;
	};
	const pending = async () => {
		await screen.findByText(`Opening ${label}…`);
		await entered.promise;
	};
	const fails = () => request.reject(new Error(`${label} unavailable`));

	return {
		panels: { ...repoPanels, [component]: load },
		requested: entered.promise,
		fails,
		pending,
		failed: async () => {
			await pending();
			fails();
			await screen.findByText(`Could not load ${label}.`);
		},
		expectCancelled: () => {
			expect(screen.queryByText(`Opening ${label}…`)).toBeNull();
			expect(screen.queryByText(`Could not load ${label}.`)).toBeNull();
		},
	};
}
