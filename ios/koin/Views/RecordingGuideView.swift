import SwiftUI

struct RecordingGuideView: View {

    @State private var showExamples = false

    private let reminders: [(String, String)] = [
        ("arrow.left.arrow.right", "Transaction type"),
        ("wallet.bifold", "Account"),
        ("tag", "Category"),
        ("eurosign.circle", "Amount"),
        ("calendar", "Date"),
        ("text.alignleft", "Description")
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {

            Label(
                "What to include in your recording",
                systemImage: "lightbulb"
            )
            .font(.subheadline.weight(.semibold))

            LazyVGrid(
                columns: [
                    GridItem(.flexible(), alignment: .leading),
                    GridItem(.flexible(), alignment: .leading)
                ],
                alignment: .leading,
                spacing: 12
            ) {
                ForEach(reminders, id: \.1) { reminder in
                    Label {
                        Text(reminder.1)
                            .font(.caption)
                    } icon: {
                        Image(systemName: reminder.0)
                            .foregroundStyle(.secondary)
                    }
                }
            }

            Text(
                "Speak naturally in Italian, including the important details."
            )
            .font(.caption)
            .foregroundStyle(.secondary)

            Divider()

            Button {
                withAnimation(.easeInOut(duration: 0.2)) {
                    showExamples.toggle()
                }
            } label: {
                HStack {
                    Text("Italian recording examples")
                        .font(.subheadline.weight(.medium))

                    Spacer()

                    Image(
                        systemName: showExamples
                            ? "chevron.up"
                            : "chevron.down"
                    )
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)

            if showExamples {
                VStack(alignment: .leading, spacing: 12) {

                    example(
                        title: "Expense",
                        text: """
                        Spesa di 12 euro e 50 al supermercato, \
                        categoria alimentari, pagata con account \
                        Contanti, oggi. Descrizione: spesa settimanale.
                        """
                    )

                    example(
                        title: "Transfer",
                        text: """
                        Trasferimento di 100 euro oggi \
                        dall'account Conto corrente \
                        all'account Risparmi.
                        """
                    )
                }
                .transition(.opacity.combined(with: .move(edge: .top)))
            }
        }
        .padding(16)
        .background(
            Color(.secondarySystemGroupedBackground),
            in: RoundedRectangle(cornerRadius: 16)
        )
    }

    private func example(
        title: String,
        text: String
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.caption.weight(.semibold))

            Text(text)
                .font(.caption)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

#Preview {
    RecordingGuideView()
        .padding()
}
