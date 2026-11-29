/* Compiles rig_calc.formula.txt as C so it can be compared with the DLL.
 * Formula Node terminals become globals with the same names (all DBL). */
#include <math.h>

typedef double float64;
typedef int int32;
#define abs(x) fabs(x)

#define IN(name) double name
#define ARR(name, n) double name[n]

/* Inputs */
IN(rig_type); IN(pto); IN(gear_count); IN(downstream); IN(exp_front); IN(exp_rear);
IN(exp_pto); IN(tol_pct); IN(min_speed); IN(min_power); IN(mid_measured); IN(b2b_ratio1);
IN(agb_rear); IN(split_tol); IN(diff_lock); IN(gear_count2); ARR(gears2, 12);
ARR(speed, 8); ARR(mtq, 8); ARR(rtq, 8); ARR(src, 8); ARR(tsign, 8); ARR(ssign, 8);
ARR(sgb_i, 8); ARR(eff_m, 8); ARR(eff_u, 8); ARR(friction, 8); ARR(gears, 12);

/* Outputs */
ARR(sh_tq, 8); ARR(sh_n, 8); ARR(sh_p, 8);
IN(p_in); IN(p_out); IN(p_loss); IN(eff); IN(eff_valid); IN(eff_plaus); IN(flow);
IN(eff1); IN(eff2); IN(eff_est); IN(ratio_valid); IN(r_all); IN(gear); IN(gear_err);
IN(r_front); IN(r_front_err); IN(r_rear); IN(r_rear_err); IN(r_pto); IN(r_pto_err);
IN(dn_front); IN(dn_rear); IN(spl_lf); IN(spl_lr); IN(spl_front); IN(p_pto);
IN(pto_share); IN(tq_ratio); IN(r_t1); IN(r_t2); IN(gear2); IN(gear2_err); IN(exp_split); IN(split_err); IN(split_chk);

void formula_node(void)
{
#include "../rig_calc.formula.txt"
}
