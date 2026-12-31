import { invoke } from "@tauri-apps/api/core";
import {
	ChevronUp,
	ChevronDown,
	Wallet,
	ChartColumn,
	Mic,
	Tags,
	Plus,
	Database,
	ArrowLeftRight,
} from "lucide-react";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";
import version from "../VERSION?raw";

type Account = { id: number; name: string; currency: string; balance: number };
type Category = { id: number; name: string; type: string };
type Entry = {
	transaction_id: number;
	date: string;
	account: string;
	category: string | null;
	description: string | null;
	amount: number;
};
type Recording = {
	id: number;
	created_at_ms: number;
	transcription: string;
	mime_type: string;
	extraction?: {
		accountName: string;
		accountTo: string;
		categoryName: string;
		categoryType: string;
		amount: number;
		description: string;
		occurredAt: string;
	};
};
type Data = {
	path: string;
	accounts: Account[];
	categories: Category[];
	entries: Entry[];
	recordings: Recording[];
	today: string;
	notice: string;
	offerOllama: boolean;
	recording: boolean;
};
type Report = {
	months: string[];
	net: number[];
	expenses: { category: string; months: number[]; average: number }[];
};
const tabs = ["Conti e movimenti", "Categorie", "Report", "Audio"];
const icons = [Wallet, Tags, ChartColumn, Mic];
const kinds = {
	EXPENSE: "Uscita",
	INCOME: "Entrata",
	TRANSFER: "Trasferimento",
};
const money = (n: number) =>
	(n / 100).toLocaleString("it-IT", {
		minimumFractionDigits: 2,
		maximumFractionDigits: 2,
	});
const call = <T,>(action: string, fields: object = {}) =>
	invoke<T>("execute", { request: { action, ...fields } });
const fields = (e: FormEvent<HTMLFormElement>) => {
	e.preventDefault();
	return Object.fromEntries(new FormData(e.currentTarget)) as Record<
		string,
		string
	>;
};

function Entries({ entries }: { entries: Entry[] }) {
	return entries.length ? (
		<table>
			<thead>
				<tr>
					<th>Data</th>
					<th>Movimento</th>
					<th>Conto</th>
					<th>Importo</th>
				</tr>
			</thead>
			<tbody>
				{entries.map((item) => (
					<tr key={JSON.stringify([item.transaction_id, item.account])}>
						<td>{item.date.split("-").reverse().join("/")}</td>
						<td>
							{item.category || "Trasferimento"}
							<small>{item.description}</small>
						</td>
						<td>{item.account}</td>
						<td
							className={
								item.amount > 0 ? "gain" : item.amount < 0 ? "loss" : ""
							}
						>
							{item.amount > 0 ? "+" : ""}
							{money(item.amount)}
						</td>
					</tr>
				))}
			</tbody>
		</table>
	) : (
		<p>Nessun movimento.</p>
	);
}
function Playback({ item }: { item: Recording }) {
	const [url, setUrl] = useState("");
	const [error, setError] = useState("");
	useEffect(() => {
		let active = true;
		let link = "";
		invoke<ArrayBuffer>("audio", { id: item.id })
			.then((bytes) => {
				if (active) {
					link = URL.createObjectURL(
						new Blob([bytes], { type: item.mime_type }),
					);
					setUrl(link);
				}
			})
			.catch((e) => setError(String(e)));
		return () => {
			active = false;
			URL.revokeObjectURL(link);
		};
	}, [item]);
	return (
		<>
			{error}
			{url && (
				<audio controls src={url}>
					<track
						kind="captions"
						srcLang="it"
						src={`data:text/vtt;charset=utf-8,${encodeURIComponent(`WEBVTT\n\n00:00:00.000 --> 99:00:00.000\n${item.transcription}`)}`}
					/>
				</audio>
			)}
		</>
	);
}

function History({ data }: { data: Data }) {
	const [filters, setFilters] = useState<object>({});
	const [history, setHistory] = useState<Entry[]>();
	const [error, setError] = useState("");
	useEffect(() => {
		let active = true;
		setError("");
		call<Entry[]>("history", filters)
			.then((entries) => {
				if (active) setHistory(entries);
			})
			.catch((reason) => {
				if (active) setError(String(reason));
			});
		return () => {
			active = false;
		};
	}, [filters]);
	return (
		<>
			<form
				className="row"
				onSubmit={(event) => event.preventDefault()}
				onChange={(event) => {
					const values = new FormData(event.currentTarget);
					setFilters({
						account: Number(values.get("account")) || null,
						category: values.get("category")
							? Number(values.get("category"))
							: null,
						from: values.get("from") || null,
						through: values.get("through") || null,
					});
				}}
				onReset={() => setFilters({})}
			>
				<select name="account" aria-label="Conto">
					<option value="">Tutti i conti</option>
					{data.accounts.map((a) => (
						<option key={a.id} value={a.id}>
							{a.name}
						</option>
					))}
				</select>
				<select name="category" aria-label="Categoria">
					<option value="">Tutte le categorie</option>
					<option value="0">Trasferimenti</option>
					{data.categories.map((c) => (
						<option key={c.id} value={c.id}>
							{c.name}
						</option>
					))}
				</select>
				<label>
					Dal
					<input name="from" type="date" />
				</label>
				<label>
					Al
					<input name="through" type="date" />
				</label>

				<button type="reset">Azzera filtri</button>
			</form>
			{error ? (
				<p role="alert">{error}</p>
			) : (
				<Entries entries={history ?? data.entries} />
			)}
		</>
	);
}

function MonthlyReport({ today }: { today: string }) {
	const [month, setMonth] = useState(
		() => new Date(`${today.slice(0, 7)}-01T00:00:00Z`),
	);
	const [report, setReport] = useState<Report>();
	const [error, setError] = useState("");
	const label = month.toLocaleDateString("it-IT", {
		month: "long",
		year: "numeric",
		timeZone: "UTC",
	});
	function changeMonth(step: number) {
		setMonth(
			(current) =>
				new Date(
					Date.UTC(current.getUTCFullYear(), current.getUTCMonth() + step, 1),
				),
		);
	}
	useEffect(() => {
		let active = true;
		setError("");
		call<Report>("report", { date: month.toISOString().slice(0, 10) })
			.then((value) => {
				if (active) setReport(value);
			})
			.catch((reason) => {
				if (active) setError(String(reason));
			});
		return () => {
			active = false;
		};
	}, [month]);
	return (
		<>
			<fieldset
				className="month"
				aria-label="Mese del report"
				onKeyDown={(event) => {
					if (event.key === "ArrowUp" || event.key === "ArrowDown") {
						event.preventDefault();
						changeMonth(event.key === "ArrowUp" ? 1 : -1);
					}
				}}
			>
				<span aria-live="polite">{label}</span>
				<div>
					<button
						type="button"
						aria-label="Mese successivo"
						title="Mese successivo"
						onClick={() => changeMonth(1)}
					>
						<ChevronUp />
					</button>
					<button
						type="button"
						aria-label="Mese precedente"
						title="Mese precedente"
						onClick={() => changeMonth(-1)}
					>
						<ChevronDown />
					</button>
				</div>
			</fieldset>
			{error && <p role="alert">{error}</p>}
			{report && !error && (
				<div className="scroll">
					<table>
						<thead>
							<tr>
								<th>Categoria</th>
								{report.months.map((m) => (
									<th key={m}>{m.slice(0, 7)}</th>
								))}
								<th>Media</th>
							</tr>
						</thead>
						<tbody>
							{report.expenses.map((r) => (
								<tr key={r.category}>
									<td>{r.category}</td>
									{r.months.map((n, i) => (
										<td key={report.months[i]}>{money(n)}</td>
									))}
									<td>{money(r.average)}</td>
								</tr>
							))}
							<tr>
								<th>Netto</th>
								{report.net.map((n, i) => (
									<td key={report.months[i]}>{money(n)}</td>
								))}
								<td />
							</tr>
						</tbody>
					</table>
				</div>
			)}
		</>
	);
}

function App() {
	const [data, setData] = useState<Data>();
	const [page, setPage] = useState(0);
	const [panel, setPanel] = useState("");
	const [busy, setBusy] = useState(false);
	const [message, setMessage] = useState("");
	const [filterRevision, setFilterRevision] = useState(0);

	const [account, setAccount] = useState<Account>();
	const [record, setRecord] = useState<Recording>();
	const [kind, setKind] = useState("EXPENSE");
	const [logs, setLogs] = useState<string[]>();
	const run = useCallback(async (action: string, params: object = {}) => {
		setBusy(true);
		setMessage("");
		try {
			const result = await call<Data>(action, params);
			if (result) {
				setData(result);
				setMessage(result.notice);
				setPanel(result.offerOllama ? "Avviare Ollama?" : "");

				setFilterRevision((value) => value + 1);

				setLogs(undefined);
				if (action === "open") setPage(0);
			}
		} catch (e) {
			if (action === "stop")
				setData((current) => current && { ...current, recording: false });
			setMessage(String(e));
		} finally {
			setBusy(false);
		}
	}, []);
	useEffect(() => {
		void run("restore");
	}, [run]);
	const loadLogs = async () => {
		setBusy(true);
		setMessage("");
		try {
			setLogs(await call<string[]>("logs"));
		} catch (e) {
			setMessage(String(e));
		} finally {
			setBusy(false);
		}
	};

	const open = (name: string) => {
		setMessage("");
		setPanel(name);
	};
	const database = (
		<div className="row">
			<button type="button" onClick={() => run("open", { create: true })}>
				Crea database
			</button>
			<button type="button" onClick={() => run("open", { create: false })}>
				Apri database
			</button>
		</div>
	);
	const status = (
		<div role="status">
			{busy
				? data
					? "Operazione in corso…"
					: "Apertura database e avvio di Whisper…"
				: message}
		</div>
	);
	if (!data)
		return (
			<main className="welcome">
				<h1>Koin</h1>
				<p>Scegli il database dei tuoi conti.</p>
				<fieldset disabled={busy}>{database}</fieldset>
				{status}
			</main>
		);
	const accounts = data.accounts.map((a) => (
		<option key={a.id}>{a.name}</option>
	));
	const review = panel === "Revisione" ? record?.extraction : undefined;
	const movement = panel === "Movimento" || panel === "Revisione";
	function submit(e: FormEvent<HTMLFormElement>) {
		const values = fields(e);
		if (panel === "Revisione") {
			const amount = Number(values.amount.replace(",", "."));
			if (!Number.isFinite(amount) || amount <= 0) {
				setMessage("Inserisci un importo positivo.");
				return;
			}
			void run("confirm", {
				id: record?.id,
				review: {
					amount,
					categoryType: kind,
					accountName: values.account,
					accountTo: values.to,
					categoryName: values.category,
					occurredAt: values.date,
					description: values.description,
				},
			});
		} else if (panel === "Saldo")
			void run("reconcile", { id: account?.id, ...values });
		else if (panel === "Conto") void run("account", values);
		else if (panel === "Categoria") void run("category", values);
		else void run("movement", { to: "", category: "", ...values });
	}
	return (
		<div className="layout">
			<aside>
				<h2>
					<Wallet />
					<span>Koin <small>{version.trim()}</small></span>
				</h2>
				{tabs.map((name, i) => {
					const Icon = icons[i];
					return (
						<button
							type="button"
							key={name}
							disabled={busy || data.recording}
							className={page === i ? "active" : ""}
							onClick={() => {
								setPage(i);
								setPanel("");
								setMessage("");
							}}
						>
							<Icon />
							{name}
						</button>
					);
				})}
				<button
					type="button"
					className="db"
					disabled={busy || data.recording}
					onClick={() => open("Database")}
				>
					<Database />
					Database
				</button>
			</aside>
			<main>
				<header>
					<h1>{tabs[page]}</h1>
					{page < 2 && (
						<div className="row">
							{(page === 0 ? ["Conto", "Movimento"] : ["Categoria"]).map(
								(name) => (
									<button
										key={name}
										type="button"
										disabled={busy}
										className={name === "Conto" ? "" : "primary"}
										onClick={() => {
											setKind("EXPENSE");
											setRecord(undefined);
											open(name);
										}}
									>
										<Plus />
										{name === "Categoria"
											? "Nuova categoria"
											: name === "Conto"
												? "Nuovo conto"
												: "Nuovo movimento"}
									</button>
								),
							)}
						</div>
					)}
				</header>
				{!panel && status}
				<fieldset disabled={busy}>
					{page === 0 && (
						<>
							<div className="cards accounts">
								{data.accounts.map((a) => (
									<article key={a.id}>
										<span title={a.name}>{a.name}</span>
										<strong>
											{money(a.balance)} <small>{a.currency}</small>
										</strong>
										<button
											type="button"
											onClick={() => {
												setAccount(a);
												open("Saldo");
											}}
										>
											Riconcilia saldo
										</button>
									</article>
								))}
							</div>
							{!accounts.length && <p>Crea il primo conto per iniziare.</p>}
							<h2>Movimenti</h2>
							<History key={filterRevision} data={data} />
						</>
					)}
					{page === 1 && (
						<div className="cards">
							{["EXPENSE", "INCOME"].map((type) => (
								<article key={type}>
									<h2>{type === "EXPENSE" ? "Uscite" : "Entrate"}</h2>
									{data.categories
										.filter((c) => c.type === type)
										.map((c) => (
											<p key={c.id}>{c.name}</p>
										))}
								</article>
							))}
						</div>
					)}
					{page === 2 && <MonthlyReport today={data.today} />}
					{page === 3 && (
						<>
							<div className="row">
								<button
									type="button"
									className="primary"
									onClick={() => run(data.recording ? "stop" : "record")}
								>
									<Mic />
									{data.recording ? "Ferma e salva" : "Registra"}
								</button>
								{!data.recording && (
									<>
										<button type="button" onClick={() => run("import")}>
											Importa audio
										</button>
										<button type="button" onClick={() => run("process")}>
											Trascrivi e analizza
										</button>
									</>
								)}
							</div>
							<fieldset disabled={data.recording}>
								<details>
									<summary>Servizi locali</summary>
									<div className="row">
										{["Whisper", "Ollama"].map((name) => (
											<button
												type="button"
												key={name}
												onClick={() => run("service", { name })}
											>
												Avvia {name}
											</button>
										))}
										<button type="button" onClick={() => loadLogs()}>
											Log Ollama
										</button>
									</div>
									<pre>{logs?.join("\n")}</pre>
								</details>
								{data.recordings.map((item) => (
									<article key={item.id}>
										<small>
											{new Date(item.created_at_ms).toLocaleString("it-IT")}
										</small>
										<p>{item.transcription || "In attesa di trascrizione"}</p>
										<div className="row">
											<button
												type="button"
												onClick={() => {
													setRecord(item);
													setKind(item.extraction?.categoryType || "EXPENSE");
													open("Revisione");
												}}
											>
												Rivedi
											</button>
											<button
												type="button"
												onClick={() => {
													setRecord(item);
													open("Elimina registrazione");
												}}
											>
												Elimina
											</button>
										</div>
									</article>
								))}
							</fieldset>
						</>
					)}
				</fieldset>
				{panel && (
					<div className="overlay">
						<fieldset className="dialog" disabled={busy}>
							<header>
								<h2>{panel}</h2>
								<button type="button" onClick={() => setPanel("")}>
									Chiudi
								</button>
							</header>
							{status}
							{panel === "Avviare Ollama?" ? (
								<div className="row">
									<button type="button" onClick={() => setPanel("")}>
										No
									</button>
									<button
										type="button"
										className="primary"
										onClick={() => run("service", { name: "Ollama" })}
									>
										Sì, avvia Ollama
									</button>
								</div>
							) : panel === "Database" ? (
								<>
									<p>{data.path}</p>
									{database}
								</>
							) : panel === "Elimina registrazione" ? (
								<button
									type="button"
									onClick={() => run("discard", { id: record?.id })}
								>
									Conferma eliminazione
								</button>
							) : (
								<form onSubmit={submit}>
									{panel === "Revisione" && record && (
										<>
											<Playback item={record} />
											<p>{record.transcription}</p>
										</>
									)}
									{panel === "Saldo" && (
										<p>
											{account?.name} · {money(account?.balance ?? 0)}
										</p>
									)}
									{(panel === "Conto" || panel === "Categoria") && (
										<label>
											Nome
											<input name="name" required />
										</label>
									)}
									{panel === "Conto" && (
										<label>
											Valuta
											<input name="currency" defaultValue="EUR" required />
										</label>
									)}
									{(movement || panel === "Categoria") && (
										<label>
											Tipo
											<select
												name="kind"
												value={kind}
												onChange={(e) => setKind(e.target.value)}
											>
												{Object.entries(kinds)
													.filter(([id]) => movement || id !== "TRANSFER")
													.map(([id, label]) => (
														<option key={id} value={id}>
															{label}
														</option>
													))}
											</select>
										</label>
									)}
									{movement && (
										<>
											<label>
												Conto
												<select
													name="account"
													required
													defaultValue={review?.accountName || ""}
												>
													<option value="">Scegli</option>
													{accounts}
												</select>
											</label>
											{kind === "TRANSFER" ? (
												<label>
													Destinazione
													<select
														name="to"
														required
														defaultValue={review?.accountTo || ""}
													>
														<option value="">Scegli</option>
														{accounts}
													</select>
												</label>
											) : (
												<label>
													Categoria
													<select
														key={kind}
														name="category"
														required
														defaultValue={review?.categoryName || ""}
													>
														<option value="">Scegli</option>
														{data.categories
															.filter((c) => c.type === kind)
															.map((c) => (
																<option key={c.id}>{c.name}</option>
															))}
													</select>
												</label>
											)}
											<label>
												Data
												<input
													name="date"
													type="date"
													required
													defaultValue={review?.occurredAt || data.today}
												/>
											</label>
											<label>
												Descrizione
												<input
													name="description"
													defaultValue={review?.description ?? ""}
												/>
											</label>
										</>
									)}
									{panel !== "Categoria" && (
										<label>
											{movement
												? "Importo"
												: panel === "Saldo"
													? "Saldo effettivo"
													: "Saldo iniziale"}
											<input
												name="amount"
												inputMode="decimal"
												required
												defaultValue={
													review?.amount ?? (panel === "Conto" ? "0" : "")
												}
											/>
										</label>
									)}
									<button type="submit" className="primary">
										<ArrowLeftRight />
										Salva
									</button>
								</form>
							)}
						</fieldset>
					</div>
				)}
			</main>
		</div>
	);
}
const root = document.getElementById("root");
if (root) createRoot(root).render(<App />);
