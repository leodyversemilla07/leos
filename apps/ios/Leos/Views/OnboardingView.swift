import SwiftUI

/// Making a wallet: the mobile number, the passcode, and the PIN.
struct OnboardingView: View {

    @EnvironmentObject private var viewModel: WalletViewModel

    var resetPin = false

    @State private var step = 0
    @State private var phone = ""
    @State private var code = ""
    @State private var pin = ""
    @State private var pinAgain = ""
    @State private var challengeId = ""
    @State private var devCode: String?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                if resetPin {
                    Button("Back") { viewModel.cancelPinReset() }
                        .disabled(viewModel.busy)
                }

                Text(resetPin ? "Reset PIN" : "Leos")
                    .font(.largeTitle.bold())
                    .foregroundStyle(Brand.green)

                Text(subtitle)
                    .font(.body)
                    .foregroundStyle(.secondary)

                MessageBanner(message: simulationNotice, isError: false)

                if let error = viewModel.error {
                    MessageBanner(message: error, isError: true)
                }

                switch step {
                case 0:
                    TextField("Mobile number", text: $phone)
                        .keyboardType(.phonePad)
                        .textContentType(.telephoneNumber)
                        .padding(14)
                        .background(RoundedRectangle(cornerRadius: 14).fill(Color(.secondarySystemGroupedBackground)))

                    Text("In this simulation, check the next screen for your one-time code. No SMS is sent.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)

                    PrimaryButton(title: "Send code", busy: viewModel.busy, enabled: !phone.isEmpty) {
                        viewModel.startChallenge(phone: phone, resetPin: resetPin) { challenge in
                            if let challenge {
                                challengeId = challenge.challengeId
                                devCode = challenge.devCode
                                step = 1
                            }
                        }
                    }
                    if !resetPin {
                        Button("Already have a wallet? Sign in") { viewModel.showSignIn() }
                            .disabled(viewModel.busy)
                    }

                case 1:
                    TextField("One time code", text: $code)
                        .keyboardType(.numberPad)
                        .textContentType(.oneTimeCode)
                        .padding(14)
                        .background(RoundedRectangle(cornerRadius: 14).fill(Color(.secondarySystemGroupedBackground)))

                    if let devCode {
                        Text("Development code: \(devCode)")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }

                    PrimaryButton(title: "Continue", busy: viewModel.busy, enabled: code.count == 6) {
                        step = 2
                    }

                default:
                    PinField(pin: $pin)

                    PinField(label: "Confirm PIN", pin: $pinAgain)

                    PrimaryButton(title: resetPin ? "Reset PIN" : "Create wallet", busy: viewModel.busy, enabled: pin.count == PinField.digitCount && pinAgain.count == PinField.digitCount) {
                        guard pin == pinAgain else {
                            viewModel.error = "The two PINs do not match."
                            return
                        }
                        viewModel.completeChallenge(challengeId: challengeId, code: code, pin: pin, resetPin: resetPin)
                    }
                }
            }
            .padding(24)
        }
        .onAppear {
            if resetPin && phone.isEmpty { phone = viewModel.registeredPhone() ?? "" }
        }
    }

    private var subtitle: String {
        switch step {
        case 0: return resetPin ? "Confirm your wallet number." : "A wallet for everyday payments in the Philippines."
        case 1: return "Enter the six-digit one-time code for \(phone)."
        default: return "Choose a six-digit PIN to protect your wallet."
        }
    }
}

/// Signing in to a wallet that is already on this device.
struct SignInView: View {

    @EnvironmentObject private var viewModel: WalletViewModel

    @State private var phone = ""
    @State private var pin = ""

    var body: some View {
        VStack(spacing: 20) {
            Spacer()

            Text("Leos")
                .font(.largeTitle.bold())
                .foregroundStyle(Brand.green)
            Text("Sign in to your wallet")
                .foregroundStyle(.secondary)

            if let error = viewModel.error {
                MessageBanner(message: error, isError: true)
            }

            TextField("Mobile number", text: $phone)
                .keyboardType(.phonePad)
                .padding(14)
                .background(RoundedRectangle(cornerRadius: 14).fill(Color(.secondarySystemGroupedBackground)))

            PinField(pin: $pin)

            PrimaryButton(title: "Sign in", busy: viewModel.busy, enabled: !phone.isEmpty && pin.count == PinField.digitCount) {
                viewModel.signIn(phone: phone, pin: pin)
            }

            Button("Reset PIN") { viewModel.showPinReset() }
                .disabled(viewModel.busy)
                .font(.footnote)

            Button("Use a different wallet") {
                viewModel.signOut()
            }
            .font(.footnote)

            Spacer()
        }
        .padding(24)
        .onAppear {
            if phone.isEmpty {
                phone = viewModel.registeredPhone() ?? ""
            }
        }
    }
}

/// The lock screen.
struct LockView: View {

    @EnvironmentObject private var viewModel: WalletViewModel

    @State private var pin = ""

    var body: some View {
        VStack(spacing: 20) {
            Spacer()

            Text("Leos")
                .font(.largeTitle.bold())
                .foregroundStyle(Brand.green)
            Text("Enter your six-digit PIN to open your wallet")
                .foregroundStyle(.secondary)

            if let error = viewModel.error {
                MessageBanner(message: error, isError: true)
            }

            PinField(pin: $pin)

            PrimaryButton(title: "Unlock", busy: viewModel.busy, enabled: pin.count == PinField.digitCount) {
                viewModel.unlock(pin: pin)
            }

            Button("Reset PIN") { viewModel.showPinReset() }
                .disabled(viewModel.busy)
                .font(.footnote)

            if viewModel.canUnlockWithSecret {
                Button("Use biometrics") { viewModel.unlockWithBiometrics() }
                    .disabled(viewModel.busy)
                    .font(.footnote)
            }

            Spacer()
        }
        .padding(24)
    }
}

/// A single secure input with one masked box per digit.
struct PinField: View {
    static let digitCount = 6

    var label = "PIN"
    @Binding var pin: String
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(label)
                Spacer()
                Text("\(Self.digitCount) digits").foregroundStyle(.secondary)
            }
            .font(.subheadline)
            .accessibilityHidden(true)

            ZStack {
                SecureField(label, text: Binding(
                    get: { pin },
                    set: { pin = String($0.filter { $0.isASCII && $0.isNumber }.prefix(Self.digitCount)) }
                ))
                .labelsHidden()
                .keyboardType(.numberPad)
                .foregroundStyle(.clear)
                .tint(.clear)
                .focused($focused)
                .frame(height: 48)
                .accessibilityLabel(label)
                .accessibilityHint("Enter six digits")

                HStack(spacing: 8) {
                    ForEach(0..<Self.digitCount, id: \.self) { index in
                        ZStack {
                            RoundedRectangle(cornerRadius: 8)
                                .fill(Color(.secondarySystemGroupedBackground))
                            RoundedRectangle(cornerRadius: 8)
                                .strokeBorder(focused && index == pin.count ? Brand.green : Color.secondary)
                            if index < pin.count {
                                Circle().fill(Color.primary).frame(width: 8, height: 8)
                            }
                        }
                        .frame(maxWidth: .infinity)
                        .frame(height: 48)
                    }
                }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
        }
    }
}
