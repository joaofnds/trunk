import Button from "../../../lib/ui/Button.svelte";

export class ViewLoader {
	#pending = Promise.withResolvers<{ default: typeof Button }>();
	readonly load = () => this.#pending.promise;

	resolve(): void {
		this.#pending.resolve({ default: Button });
	}

	fail(): void {
		this.#pending.reject(new Error("editor unavailable"));
	}

	nextLoad(): void {
		this.#pending = Promise.withResolvers<{ default: typeof Button }>();
	}
}
