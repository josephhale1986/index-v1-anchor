#!/usr/bin/env python3
from decimal import Decimal, getcontext, ROUND_CEILING, ROUND_FLOOR
getcontext().prec = 40

BACKING = {
    "JitoSOL": Decimal("50") / Decimal("95"),
    "HTTPS": Decimal("25") / Decimal("95"),
    "HAIL": Decimal("20") / Decimal("95"),
}
LIQUIDITY_RATE = Decimal("0.05")
LP_BATCH = Decimal("25")


def money(x):
    return f"${x.quantize(Decimal('0.01')):,.2f}"


def retail_mint(gross_usdc: Decimal, nav: Decimal):
    lp = gross_usdc * LIQUIDITY_RATE
    backing = gross_usdc - lp
    index_out = backing / nav
    return backing, lp, index_out


def main():
    print("INDEX V1 economic simulation")
    print("Backing-only weights:")
    for name, weight in BACKING.items():
        print(f"  {name:8s}: {(weight * 100):.6f}%")

    print("\nRetail examples at NAV=$1.00")
    reserve = Decimal("0")
    for gross in map(Decimal, ["100", "250", "150", "500"]):
        backing, lp, index_out = retail_mint(gross, Decimal("1"))
        reserve += lp
        batches = int(reserve // LP_BATCH)
        deployed = LP_BATCH * batches
        reserve -= deployed
        print(
            f"gross={money(gross):>10}  backing={money(backing):>10}  "
            f"INDEX={index_out:.4f}  LP+={money(lp):>8}  "
            f"deploy={money(deployed):>8}  reserve={money(reserve):>8}"
        )

    print("\nNAV sensitivity from normalized backing weights")
    moves = {"JitoSOL": Decimal("0.10"), "HTTPS": Decimal("0.20"), "HAIL": Decimal("-0.25")}
    basket_return = sum(BACKING[k] * v for k, v in moves.items())
    print(f"JitoSOL +10%, HTTPS +20%, HAIL -25% => INDEX ~= {(basket_return*100):.4f}%")
    print(f"NAV $1.00 => ${(Decimal('1') + basket_return):.6f}")

    print("\nExample at NAV=$1.25")
    backing, lp, index_out = retail_mint(Decimal("100"), Decimal("1.25"))
    print(f"$100 gross -> {money(backing)} backing + {money(lp)} liquidity contribution")
    print(f"Buyer receives {index_out:.4f} INDEX at $1.25 NAV")


if __name__ == "__main__":
    main()
