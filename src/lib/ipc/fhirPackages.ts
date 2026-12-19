// FHIR profile packages — IPC bindings.
//
// A package is a FHIR NPM `.tgz` (hl7.fhir.r4.core, a national IG, a site's
// own profiles). Installing one distils its StructureDefinitions into
// <config>/BridgeLab/fhir-packages/ so startup does not re-read the archive.

import { invoke } from '@tauri-apps/api/core';

export interface FhirPackageInfo {
	name: string;
	version: string;
	title: string;
	fhir_version: string;
	profile_count: number;
	/** Carried by the binary (the FHIR R4 core): always present, not removable. */
	builtin: boolean;
}

/** A limit on what BridgeLab keeps from a package: the size of its
 *  distilled index (MB), the definitions it holds, the items it holds
 *  (elements, their types and reference targets, the parts of fixed
 *  values), one text (KB) or one fixed value or pattern (KB), with where
 *  that text or value is (`url`, `element.path`, `element.fixed`…). */
export interface FhirPackageLimit {
	kind: 'bytes' | 'definitions' | 'items' | 'text' | 'fixed';
	limit: number;
	field?: string | null;
}

/** A distilled package in the packages folder that was not loaded because
 *  it goes past a limit (installed before the limits, or put there by hand). */
export interface FhirPackageNotLoaded extends FhirPackageLimit {
	file: string;
}

export async function listFhirPackages(): Promise<FhirPackageInfo[]> {
	return invoke('fhir_packages_list');
}

export async function fhirPackagesNotLoaded(): Promise<FhirPackageNotLoaded[]> {
	return invoke('fhir_packages_not_loaded');
}

/** The limit an install was refused for, read from its error:
 *  `FHIR_PACKAGE_LIMIT:<kind>:<limit>:`, then `<field>:` for a text or a
 *  fixed value, then the reason in English. */
export function parsePackageLimit(err: unknown): FhirPackageLimit | null {
	const m = /^FHIR_PACKAGE_LIMIT:(?:(bytes|definitions|items):(\d+):|(text|fixed):(\d+):([^:]+):)/.exec(String(err));
	if (!m) return null;
	if (m[1]) return { kind: m[1] as 'bytes' | 'definitions' | 'items', limit: Number(m[2]) };
	return { kind: m[3] as 'text' | 'fixed', limit: Number(m[4]), field: m[5] };
}

type Translate = (key: string, params?: Record<string, string | number>) => string;

/** Why a package goes past a limit, in the user's language. */
export function describePackageLimit(limit: FhirPackageLimit, tr: Translate, locale = 'en'): string {
	const n = new Intl.NumberFormat(locale).format(limit.limit);
	return tr(`fhirPackages.limit.${limit.kind}`, { limit: n, field: limit.field ?? '' });
}

/** An install error in the user's language: the limit the package goes
 *  past, the upgrade notice, or the English text as it came. */
export function describeInstallError(
	e: unknown,
	tr: Translate,
	upgrade: (err: unknown) => { tier: string } | null,
	locale = 'en',
): string {
	const limit = parsePackageLimit(e);
	if (limit) return tr('fhirPackages.notInstalled', { reason: describePackageLimit(limit, tr, locale) });
	const up = upgrade(e);
	return up ? tr('upgrade.required', { tier: up.tier }) : String(e);
}

/** A package the last load left out, in the user's language. */
export function describeNotLoaded(left: FhirPackageNotLoaded, tr: Translate, locale = 'en'): string {
	return tr('fhirPackages.notLoaded', { file: left.file, reason: describePackageLimit(left, tr, locale) });
}

export async function reloadFhirPackages(): Promise<FhirPackageInfo[]> {
	return invoke('fhir_packages_reload');
}

/** Install from a `.tgz` on disk. Slow for a core package — show progress. */
export async function installFhirPackage(path: string): Promise<FhirPackageInfo[]> {
	return invoke('fhir_packages_install', { path });
}

export async function removeFhirPackage(name: string, version: string): Promise<FhirPackageInfo[]> {
	return invoke('fhir_packages_remove', { name, version });
}

export async function fhirPackagesDir(): Promise<string> {
	return invoke('fhir_packages_dir');
}
