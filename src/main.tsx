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
const tabs = ["Accounts & transactions", "Categories", "Report", "Audio"];
const icons = [Wallet, Tags, ChartColumn, Mic];
const kinds = {
	EXPENSE: "Expense",
	INCOME: "Income",
	TRANSFER: "Transfer",
};
const money = (n: number) =>
	(n / 100).toLocaleString("en-US", {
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
					<th>Date</th>
					<th>Transaction</th>
					<th>Account</th>
					<th>Amount</th>
				</tr>
			</thead>
			<tbody>
				{entries.map((item) => (
					<tr key={JSON.stringify([item.transaction_id, item.account])}>
						<td>
							{new Date(item.date).toLocaleDateString("en-US", {
								timeZone: "UTC",
							})}
						</td>
						<td>
							{item.category || "Transfer"}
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
		<p>No transactions.</p>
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
				<select name="account" aria-label="Account">
					<option value="">All accounts</option>
					{data.accounts.map((a) => (
						<option key={a.id} value={a.id}>
							{a.name}
						</option>
					))}
				</select>
				<select name="category" aria-label="Category">
					<option value="">All categories</option>
					<option value="0">Transfers</option>
					{data.categories.map((c) => (
						<option key={c.id} value={c.id}>
							{c.name}
						</option>
					))}
				</select>
				<label>
					From
					<input name="from" type="date" />
				</label>
				<label>
					Through
					<input name="through" type="date" />
				</label>

				<button type="reset">Reset filters</button>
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
	const label = month.toLocaleDateString("en-US", {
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
				aria-label="Report month"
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
						aria-label="Next month"
						title="Next month"
						onClick={() => changeMonth(1)}
					>
						<ChevronUp />
					</button>
					<button
						type="button"
						aria-label="Previous month"
						title="Previous month"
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
								<th>Category</th>
								{report.months.map((m) => (
									<th key={m}>{m.slice(0, 7)}</th>
								))}
								<th>Average</th>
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
								<th>Net</th>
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
				setPanel(result.offerOllama ? "Start Ollama?" : "");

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
				Create database
			</button>
			<button type="button" onClick={() => run("open", { create: false })}>
				Open database
			</button>
		</div>
	);
	const status = (
		<div role="status">
			{busy
				? data
					? "Working…"
					: "Opening database and starting Whisper…"
				: message}
		</div>
	);
	if (!data)
		return (
			<main className="welcome">
				<h1>Koin</h1>
				<p>Choose a database for your accounts.</p>
				<fieldset disabled={busy}>{database}</fieldset>
				{status}
			</main>
		);
	const accounts = data.accounts.map((a) => (
		<option key={a.id}>{a.name}</option>
	));
	const review = panel === "Review" ? record?.extraction : undefined;
	const movement = panel === "Transaction" || panel === "Review";
	function submit(e: FormEvent<HTMLFormElement>) {
		const values = fields(e);
		if (panel === "Review") {
			const amount = Number(values.amount.replace(",", "."));
			if (!Number.isFinite(amount) || amount <= 0) {
				setMessage("Enter a positive amount.");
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
		} else if (panel === "Balance")
			void run("reconcile", { id: account?.id, ...values });
		else if (panel === "Account") void run("account", values);
		else if (panel === "Category") void run("category", values);
		else void run("movement", { to: "", category: "", ...values });
	}
	return (
		<div className="layout">
			<aside>
				<h2>
					<Wallet />
					<span>
						Koin <small>{version.trim()}</small>
					</span>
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
							{(page === 0 ? ["Account", "Transaction"] : ["Category"]).map(
								(name) => (
									<button
										key={name}
										type="button"
										disabled={busy}
										className={name === "Account" ? "" : "primary"}
										onClick={() => {
											setKind("EXPENSE");
											setRecord(undefined);
											open(name);
										}}
									>
										<Plus />
										{name === "Category"
											? "New category"
											: name === "Account"
												? "New account"
												: "New transaction"}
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
												open("Balance");
											}}
										>
											Reconcile balance
										</button>
									</article>
								))}
							</div>
							{!accounts.length && (
								<p>Create your first account to get started.</p>
							)}
							<h2>Transactions</h2>
							<History key={filterRevision} data={data} />
						</>
					)}
					{page === 1 && (
						<div className="cards">
							{["EXPENSE", "INCOME"].map((type) => (
								<article key={type}>
									<h2>{type === "EXPENSE" ? "Expenses" : "Income"}</h2>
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
									{data.recording ? "Stop and save" : "Record"}
								</button>
								{!data.recording && (
									<>
										<button type="button" onClick={() => run("import")}>
											Import audio
										</button>
										<button type="button" onClick={() => run("process")}>
											Transcribe and analyze
										</button>
									</>
								)}
							</div>
							<fieldset disabled={data.recording}>
								<details>
									<summary>Local services</summary>
									<div className="row">
										{["Whisper", "Ollama"].map((name) => (
											<button
												type="button"
												key={name}
												onClick={() => run("service", { name })}
											>
												Start {name}
											</button>
										))}
										<button type="button" onClick={() => loadLogs()}>
											Ollama logs
										</button>
									</div>
									<pre>{logs?.join("\n")}</pre>
								</details>
								{data.recordings.map((item) => (
									<article key={item.id}>
										<small>
											{new Date(item.created_at_ms).toLocaleString("en-US")}
										</small>
										<p>{item.transcription || "Awaiting transcription"}</p>
										<div className="row">
											<button
												type="button"
												onClick={() => {
													setRecord(item);
													setKind(item.extraction?.categoryType || "EXPENSE");
													open("Review");
												}}
											>
												Review
											</button>
											<button
												type="button"
												onClick={() => {
													setRecord(item);
													open("Delete recording");
												}}
											>
												Delete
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
									Close
								</button>
							</header>
							{status}
							{panel === "Start Ollama?" ? (
								<div className="row">
									<button type="button" onClick={() => setPanel("")}>
										No
									</button>
									<button
										type="button"
										className="primary"
										onClick={() => run("service", { name: "Ollama" })}
									>
										Yes, start Ollama
									</button>
								</div>
							) : panel === "Database" ? (
								<>
									<p>{data.path}</p>
									{database}
								</>
							) : panel === "Delete recording" ? (
								<button
									type="button"
									onClick={() => run("discard", { id: record?.id })}
								>
									Confirm deletion
								</button>
							) : (
								<form onSubmit={submit}>
									{panel === "Review" && record && (
										<>
											<Playback item={record} />
											<p>{record.transcription}</p>
										</>
									)}
									{panel === "Balance" && (
										<p>
											{account?.name} · {money(account?.balance ?? 0)}
										</p>
									)}
									{(panel === "Account" || panel === "Category") && (
										<label>
											Name
											<input name="name" required />
										</label>
									)}
									{panel === "Account" && (
										<label>
											Currency
											<input name="currency" defaultValue="EUR" required />
										</label>
									)}
									{(movement || panel === "Category") && (
										<label>
											Type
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
												Account
												<select
													name="account"
													required
													defaultValue={review?.accountName || ""}
												>
													<option value="">Select</option>
													{accounts}
												</select>
											</label>
											{kind === "TRANSFER" ? (
												<label>
													Destination
													<select
														name="to"
														required
														defaultValue={review?.accountTo || ""}
													>
														<option value="">Select</option>
														{accounts}
													</select>
												</label>
											) : (
												<label>
													Category
													<select
														key={kind}
														name="category"
														required
														defaultValue={review?.categoryName || ""}
													>
														<option value="">Select</option>
														{data.categories
															.filter((c) => c.type === kind)
															.map((c) => (
																<option key={c.id}>{c.name}</option>
															))}
													</select>
												</label>
											)}
											<label>
												Date
												<input
													name="date"
													type="date"
													required
													defaultValue={review?.occurredAt || data.today}
												/>
											</label>
											<label>
												Description
												<input
													name="description"
													defaultValue={review?.description ?? ""}
												/>
											</label>
										</>
									)}
									{panel !== "Category" && (
										<label>
											{movement
												? "Amount"
												: panel === "Balance"
													? "Actual balance"
													: "Opening balance"}
											<input
												name="amount"
												inputMode="decimal"
												required
												defaultValue={
													review?.amount ?? (panel === "Account" ? "0" : "")
												}
											/>
										</label>
									)}
									<button type="submit" className="primary">
										<ArrowLeftRight />
										Save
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
