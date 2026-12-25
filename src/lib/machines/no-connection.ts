import { isTrunkError, type TrunkError } from "../invoke.js";

const NO_CONNECTION = new Set<TrunkError["code"]>([
	"machine_not_connected",
	"connection_ended",
]);

export function failedForNoConnection(rejection: unknown): boolean {
	return isTrunkError(rejection) && NO_CONNECTION.has(rejection.code);
}
