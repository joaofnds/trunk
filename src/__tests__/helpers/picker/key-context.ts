import type { PickerKeyContext } from "../../../lib/picker/recent-picker-keys.js";

export function keyContext(
	key: string,
	held: Partial<PickerKeyContext> = {},
): PickerKeyContext {
	return {
		key,
		queryEmpty: false,
		command: false,
		shift: false,
		completes: false,
		...held,
	};
}
