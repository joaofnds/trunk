import { screen } from "@testing-library/svelte";

export function countsShown() {
	return {
		files: screen.getByText(/files? changed$/).textContent,
		added: screen.queryByText(/^\+\d/)?.textContent,
		removed: screen.queryByText(/^−\d/)?.textContent,
	};
}
