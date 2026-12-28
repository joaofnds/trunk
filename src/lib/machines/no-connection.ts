import { TrunkError } from "../trunk-error.js";

const NO_CONNECTION = new Set<TrunkError["code"]>([
	"machine_not_connected",
	"machine_unreachable",
	"connection_ended",
]);

export function failedForNoConnection(rejection: unknown): boolean {
	return rejection instanceof TrunkError && NO_CONNECTION.has(rejection.code);
}
