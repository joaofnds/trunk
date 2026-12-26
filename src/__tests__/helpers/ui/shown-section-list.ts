import Laptop from "@lucide/svelte/icons/laptop";
import Share2 from "@lucide/svelte/icons/share-2";
import { render, screen } from "@testing-library/svelte";
import SectionList from "../../../lib/ui/SectionList.svelte";

export const GENERAL = { id: "general", name: "General", icon: Laptop };

export const SHARING = { id: "sharing", name: "Sharing", icon: Share2 };

export function showSections(selected: typeof GENERAL) {
	const shown: string[] = [];
	render(SectionList, {
		props: {
			label: "Settings sections",
			sections: [GENERAL, SHARING],
			selected,
			onselect: (section) => shown.push(section.id),
		},
	});

	return {
		shown,
		list: screen.getByRole("listbox", { name: "Settings sections" }),
	};
}
