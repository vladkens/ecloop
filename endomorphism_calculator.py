#!/usr/bin/env python3

# =============================================================================
# Endomorphism Private Key Variants Calculator (for secp256k1 curve)
#
# PURPOSE:
#   Given a single private key (in hex), this script calculates the 6 related
#   private keys that can be derived using the secp256k1 endomorphism trick.
#
# WHY?
#   The endomorphism property allows certain optimizations and key variants
#   that still map to valid elliptic curve points. This is useful in crypto
#   analysis, key search optimizations, and elliptic curve research.
#
# HOW TO RUN:
#   python3 endomorphism_calculator.py <private_key_hex>
#
# EXAMPLE:
#   python3 endomorphism_calculator.py 0x10000
#
# OUTPUT:
#   A list of 6 private key variants, in hex, with labels showing how they
#   were derived (Original, Negated, multiplied by Alpha, etc.).
# =============================================================================

import sys

# -------------------------------------------------------------------------
# Constant: secp256k1 curve order N
# -------------------------------------------------------------------------
# This is the size of the finite field the private keys live in.
# A valid private key must be in the range: 1 <= key < N
N = 0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141

# -------------------------------------------------------------------------
# Endomorphism constants (specific to secp256k1)
# -------------------------------------------------------------------------
# Alpha and Alpha² are special constants that, when multiplied with a key,
# give valid "equivalent" keys under the curve's endomorphism.
A1 = 0x5363ad4cc05c30e0a5261c028812645a122e22ea20816678df02967c1b23bd72  # alpha
A2 = 0xac9c52b33fa3cf1f5ad9e3fd77ed9ba4a880b9fc8ec739c2e0cfc810b51283ce  # alpha²

# -------------------------------------------------------------------------
# Modular arithmetic helpers
# -------------------------------------------------------------------------
def mod_neg(k):
    """Return the modular negation of k: (-k) mod N"""
    return (N - k) % N

def mod_mul(a, b):
    """Return modular multiplication: (a * b) mod N"""
    return (a * b) % N

# -------------------------------------------------------------------------
# Calculate the 6 possible endomorphism-related keys
# -------------------------------------------------------------------------
def calculate_endo_keys(base_key):
    """
    Given a base private key, generate all 6 variants using:
      1. Original key
      2. Negated key (-k mod N)
      3. Key × Alpha
      4. Negated (Key × Alpha)
      5. Key × Alpha²
      6. Negated (Key × Alpha²)
    """
    keys = []
    keys.append(("Original", base_key))
    keys.append(("Negated", mod_neg(base_key)))
    alpha_key = mod_mul(base_key, A1)
    keys.append(("Alpha ×", alpha_key))
    keys.append(("Neg Alpha ×", mod_neg(alpha_key)))
    alpha2_key = mod_mul(base_key, A2)
    keys.append(("Alpha² ×", alpha2_key))
    keys.append(("Neg Alpha² ×", mod_neg(alpha2_key)))
    return keys

# -------------------------------------------------------------------------
# Main execution
# -------------------------------------------------------------------------
def main():
    # Must have exactly 1 argument (the private key in hex)
    if len(sys.argv) != 2:
        print("Usage: python3 endomorphism_calculator.py <private_key_hex>")
        print("Example: python3 endomorphism_calculator.py 0x10000")
        sys.exit(1)

    # Try converting the input from hex (e.g., "0x1234" → integer)
    try:
        base_key = int(sys.argv[1], 16)
    except ValueError:
        print("Error: Invalid hex value. Example of valid input: 0x12345")
        sys.exit(1)

    # Validate range: must be between 1 and N-1
    if base_key <= 0 or base_key >= N:
        print(f"Error: Private key must be in range [1, 0x{N-1:x}]")
        sys.exit(1)

    # Generate all 6 endomorphism variants
    keys = calculate_endo_keys(base_key)

    # Display them nicely
    print(f"All 6 endomorphism variants for private key 0x{base_key:x}:")
    print("=" * 80)
    for i, (desc, key) in enumerate(keys):
        # Print index, key (padded to 64 hex chars), and description
        print(f"{i}: 0x{key:064x}  # {desc}")

# Run main() only if called directly
if __name__ == "__main__":
    main()

