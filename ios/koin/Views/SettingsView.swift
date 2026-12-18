import SwiftUI

struct SettingsView: View {

    @AppStorage(BackendSettings.hostKey)
    private var savedHost = BackendSettings.defaultHost

    @Environment(\.dismiss) private var dismiss

    @State private var editedHost = ""
    @State private var isChecking = false
    @State private var connectionResult: ConnectionResult?
    @State private var showInvalidHost = false

    private enum ConnectionResult {
        case success
        case failure(String)
    }

    var body: some View {
        Form {
            Section {
                TextField(
                    "IP address",
                    text: $editedHost
                )
                .keyboardType(.numbersAndPunctuation)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.done)
                .onChange(of: editedHost) { _, _ in
                    connectionResult = nil
                }
            } header: {
                Text("Backend")
            } footer: {
                Text(
                    "Enter only the IP address. " +
                    "The connection uses HTTP on port 8080."
                )
            }

            Section {
                Button {
                    Task {
                        await checkConnection()
                    }
                } label: {
                    HStack(spacing: 10) {
                        if isChecking {
                            ProgressView()
                        } else {
                            Image(systemName: "wifi")
                        }

                        Text(
                            isChecking
                                ? "Checking connection..."
                                : "Check connection"
                        )
                    }
                    .frame(maxWidth: .infinity)
                }
                .disabled(isChecking)

                if let connectionResult {
                    switch connectionResult {
                    case .success:
                        Label(
                            "Backend reachable",
                            systemImage: "checkmark.circle.fill"
                        )
                        .foregroundStyle(.green)

                    case .failure(let message):
                        Label {
                            Text(message)
                        } icon: {
                            Image(
                                systemName: "xmark.circle.fill"
                            )
                        }
                        .foregroundStyle(.red)
                    }
                }
            } footer: {
                Text(
                    "This checks whether the HTTP server responds " +
                    "at the specified address."
                )
            }
            Section {
                LabeledContent("Version", value: appVersion)
            } header: {
                Text("About")
            }
        }
        .navigationTitle("Settings")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button("Save") {
                    save()
                }
                .disabled(isChecking)
            }
        }
        .onAppear {
            editedHost = savedHost
        }
        .alert(
            "Invalid address",
            isPresented: $showInvalidHost
        ) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(
                "Enter a valid IP address " +
                "without http:// or a port."
            )
        }
    }

    private func save() {
        let host = editedHost.trimmingCharacters(
            in: .whitespacesAndNewlines
        )

        guard BackendSettings.baseURL(for: host) != nil else {
            showInvalidHost = true
            return
        }

        savedHost = host
        dismiss()
    }

    @MainActor
    private func checkConnection() async {
        guard !isChecking else {
            return
        }

        guard let baseURL = BackendSettings.baseURL(
            for: editedHost
        ) else {
            connectionResult = .failure(
                "Invalid IP address."
            )
            return
        }

        isChecking = true
        connectionResult = nil

        defer {
            isChecking = false
        }

        let url = baseURL
            .appendingPathComponent("health")

        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.timeoutInterval = 8

        let configuration = URLSessionConfiguration.ephemeral
        configuration.waitsForConnectivity = true
        configuration.timeoutIntervalForResource = 30
        let session = URLSession(configuration: configuration)
        defer { session.finishTasksAndInvalidate() }

        do {
            let (_, response) = try await session.data(
                for: request
            )

            guard let httpResponse = response as? HTTPURLResponse else {
                connectionResult = .failure(
                    "Invalid response from the server."
                )
                return
            }

            if (200...299).contains(httpResponse.statusCode) {
                connectionResult = .success
            } else {
                connectionResult = .failure(
                    "The server responded with HTTP " +
                    "\(httpResponse.statusCode)."
                )
            }
        } catch {
            connectionResult = .failure(
                "Could not reach \(url.absoluteString). " +
                "\(error.localizedDescription) " +
                "Make sure Koin is running on your computer and local network access is enabled in iOS Settings."
            )
        }
    }

    private var appVersion: String {
        let version = Bundle.main.object(
            forInfoDictionaryKey: "CFBundleShortVersionString"
        ) as? String ?? "—"

        let build = Bundle.main.object(
            forInfoDictionaryKey: "CFBundleVersion"
        ) as? String ?? "—"

        return "\(version) (\(build))"
    }
}

#Preview {
    NavigationStack {
        SettingsView()
    }
}
